mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::thread;

use common::TempDir;
use decksplit_platform::sha256_hex;
use decksplit_prism::{
    InstallError, InstallPhase, PrismRelease, detect_prism_executable, install_latest_prism,
    install_prism_archive, install_prism_release, prism_install_needed,
};
use flate2::Compression;
use flate2::write::GzEncoder;

enum Entry {
    File {
        path: &'static str,
        data: &'static [u8],
        mode: u32,
    },
    Symlink {
        path: &'static str,
        target: &'static str,
    },
}

fn make_archive(entries: &[Entry]) -> Vec<u8> {
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut builder = tar::Builder::new(encoder);
    for entry in entries {
        match entry {
            Entry::File { path, data, mode } => {
                let mut header = tar::Header::new_gnu();
                header.set_size(data.len() as u64);
                header.set_mode(*mode);
                header.set_mtime(0);
                header.set_cksum();
                builder
                    .append_data(&mut header, path, &data[..])
                    .expect("append file");
            }
            Entry::Symlink { path, target } => {
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                header.set_mode(0o777);
                header.set_mtime(0);
                header.set_cksum();
                builder
                    .append_link(&mut header, path, target)
                    .expect("append link");
            }
        }
    }
    let encoder = builder.into_inner().expect("finish tar");
    encoder.finish().expect("finish gzip")
}

fn standard_prism_archive() -> Vec<u8> {
    make_archive(&[
        Entry::File {
            path: "PrismLauncher",
            data: b"#!/bin/sh\nexit 0\n",
            mode: 0o755,
        },
        Entry::File {
            path: "share/data.txt",
            data: b"runtime-data",
            mode: 0o644,
        },
        Entry::File {
            path: "portable.txt",
            data: b"archive-portable",
            mode: 0o644,
        },
        Entry::Symlink {
            path: "lib",
            target: "share",
        },
    ])
}

fn leftover_staging(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".decksplit-prism-install-"))
        .collect()
}

fn serve_once(body: Vec<u8>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let address = listener.local_addr().expect("local addr");
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept request");
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while stream.read(&mut byte).unwrap_or(0) == 1 {
            request.push(byte[0]);
            if request.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(headers.as_bytes());
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    });
    (
        format!("http://127.0.0.1:{}/archive.tar.gz", address.port()),
        handle,
    )
}

#[test]
fn installs_archive_into_managed_prism_dir_with_executable_and_symlink() {
    let temp = TempDir::new("install-fresh");
    let archive = temp.path().join("prism.tar.gz");
    fs::write(&archive, standard_prism_archive()).unwrap();
    let root = temp.path().join("root");

    let outcome = install_prism_archive(&root, &archive).expect("install archive");
    assert_eq!(outcome.release, "local archive");
    assert_eq!(outcome.executable, "PrismLauncher");
    assert_eq!(outcome.prism_dir, root.join("PrismLauncher"));
    assert!(!outcome.merged);
    assert!(leftover_staging(&root).is_empty());

    let exe = root.join("PrismLauncher/PrismLauncher");
    let meta = fs::metadata(&exe).unwrap();
    assert!(meta.is_file());
    assert_ne!(
        meta.permissions().mode() & 0o111,
        0,
        "executable bit preserved"
    );
    assert_eq!(fs::read(&exe).unwrap(), b"#!/bin/sh\nexit 0\n");
    assert_eq!(
        fs::read(root.join("PrismLauncher/share/data.txt")).unwrap(),
        b"runtime-data"
    );
    assert_eq!(
        fs::read_link(root.join("PrismLauncher/lib")).unwrap(),
        Path::new("share")
    );
    assert_eq!(
        detect_prism_executable(&root).unwrap(),
        Some("PrismLauncher".into())
    );
    assert!(!prism_install_needed(&root).unwrap());
}

#[test]
fn merges_into_existing_prism_dir_preserving_user_files_and_refuses_overwrite() {
    let temp = TempDir::new("install-merge");
    let archive = temp.path().join("prism.tar.gz");
    fs::write(&archive, standard_prism_archive()).unwrap();
    let root = temp.path().join("root");
    let prism = root.join("PrismLauncher");
    common::write(
        &prism.join("instances/my-pack/instance.cfg"),
        b"name=My Pack\n",
    );
    common::write(&prism.join("portable.txt"), b"user-portable");
    common::write(&prism.join("prismlauncher.cfg"), b"user-config");
    assert!(prism_install_needed(&root).unwrap());

    let outcome = install_prism_archive(&root, &archive).expect("merge install");
    assert!(outcome.merged);
    assert_eq!(outcome.executable, "PrismLauncher");
    assert_eq!(
        fs::read(prism.join("instances/my-pack/instance.cfg")).unwrap(),
        b"name=My Pack\n"
    );
    assert_eq!(
        fs::read(prism.join("portable.txt")).unwrap(),
        b"user-portable"
    );
    assert_eq!(
        fs::read(prism.join("prismlauncher.cfg")).unwrap(),
        b"user-config"
    );
    assert_eq!(
        fs::read(prism.join("share/data.txt")).unwrap(),
        b"runtime-data"
    );
    assert!(prism.join("PrismLauncher").is_file());
    assert!(!prism_install_needed(&root).unwrap());
    assert!(leftover_staging(&root).is_empty());

    let second = install_prism_archive(&root, &archive);
    assert!(matches!(second, Err(InstallError::AlreadyInstalled(_))));
    assert_eq!(
        fs::read(prism.join("portable.txt")).unwrap(),
        b"user-portable"
    );
}

#[test]
fn chooses_shallowest_executable_and_rejects_ambiguous_layouts() {
    let temp = TempDir::new("install-layout");
    let archive = temp.path().join("wrapped.tar.gz");
    let wrapped = make_archive(&[
        Entry::File {
            path: "PrismLauncher-12.0.0/PrismLauncher",
            data: b"#!/bin/sh\nexit 0\n",
            mode: 0o755,
        },
        Entry::File {
            path: "PrismLauncher-12.0.0/bin/PrismLauncher",
            data: b"#!/bin/sh\nexit 0\n",
            mode: 0o755,
        },
    ]);
    fs::write(&archive, wrapped).unwrap();
    let root = temp.path().join("wrapped-root");
    let outcome = install_prism_archive(&root, &archive).expect("wrapped archive");
    assert_eq!(outcome.executable, "PrismLauncher");
    assert!(root.join("PrismLauncher/PrismLauncher").is_file());

    let ambiguous_archive = temp.path().join("ambiguous.tar.gz");
    fs::write(
        &ambiguous_archive,
        make_archive(&[
            Entry::File {
                path: "a/PrismLauncher",
                data: b"#!/bin/sh\nexit 0\n",
                mode: 0o755,
            },
            Entry::File {
                path: "b/PrismLauncher",
                data: b"#!/bin/sh\nexit 0\n",
                mode: 0o755,
            },
        ]),
    )
    .unwrap();
    let ambiguous_root = temp.path().join("ambiguous-root");
    assert!(matches!(
        install_prism_archive(&ambiguous_root, &ambiguous_archive),
        Err(InstallError::AmbiguousLayout(_))
    ));
    assert!(!ambiguous_root.join("PrismLauncher").exists());

    let missing = temp.path().join("missing.tar.gz");
    fs::write(
        &missing,
        make_archive(&[Entry::File {
            path: "PrismLauncher",
            data: b"not executable",
            mode: 0o644,
        }]),
    )
    .unwrap();
    assert!(matches!(
        install_prism_archive(&temp.path().join("missing-root"), &missing),
        Err(InstallError::NoExecutable(_))
    ));
}

#[test]
fn rejects_unsafe_symlinks_and_symlinked_managed_targets() {
    let temp = TempDir::new("install-unsafe");
    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();

    let unsafe_link = temp.path().join("unsafe-link.tar.gz");
    fs::write(
        &unsafe_link,
        make_archive(&[
            Entry::File {
                path: "PrismLauncher",
                data: b"#!/bin/sh\nexit 0\n",
                mode: 0o755,
            },
            Entry::Symlink {
                path: "evil",
                target: "../../outside",
            },
        ]),
    )
    .unwrap();
    let root = temp.path().join("unsafe-root");
    assert!(matches!(
        install_prism_archive(&root, &unsafe_link),
        Err(InstallError::UnsafeArchive(_))
    ));
    assert!(!root.join("PrismLauncher").exists());
    assert!(leftover_staging(&root).is_empty());

    let symlink_root = temp.path().join("symlink-root");
    fs::create_dir_all(&symlink_root).unwrap();
    symlink(&outside, symlink_root.join("PrismLauncher")).unwrap();
    assert!(matches!(
        prism_install_needed(&symlink_root),
        Err(InstallError::UnsafePath { .. })
    ));
    let good = temp.path().join("good.tar.gz");
    fs::write(&good, standard_prism_archive()).unwrap();
    assert!(matches!(
        install_prism_archive(&symlink_root, &good),
        Err(InstallError::UnsafePath { .. })
    ));
    assert!(fs::read_dir(&outside).unwrap().next().is_none());
}

#[test]
fn downloads_from_local_http_verifies_digest_and_reports_progress() {
    let temp = TempDir::new("install-http");
    let body = standard_prism_archive();
    let expected_sha = sha256_hex(&body);
    let size = body.len() as u64;
    let (url, server) = serve_once(body.clone());
    let release = PrismRelease {
        tag: "12.0.0".into(),
        asset_name: "PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz".into(),
        download_url: url,
        size: Some(size),
        sha256: Some(expected_sha),
    };
    let root = temp.path().join("root");
    let mut phases = Vec::new();
    let outcome = install_prism_release(&root, &release, &mut |phase| phases.push(phase))
        .expect("local HTTP install");
    server.join().unwrap();
    assert_eq!(outcome.release, "12.0.0");
    assert_eq!(outcome.asset, release.asset_name);
    assert!(
        phases
            .iter()
            .any(|phase| matches!(phase, InstallPhase::Downloading { downloaded, total, .. } if *downloaded == size && *total == Some(size)))
    );
    assert!(
        phases.iter().any(
            |phase| matches!(phase, InstallPhase::Verifying { release } if release == "12.0.0")
        )
    );
    assert!(
        phases.iter().any(
            |phase| matches!(phase, InstallPhase::Extracting { release } if release == "12.0.0")
        )
    );
    assert!(root.join("PrismLauncher/PrismLauncher").is_file());
    assert!(leftover_staging(&root).is_empty());

    let (url, server) = serve_once(standard_prism_archive());
    let bad_digest = PrismRelease {
        tag: "12.0.0".into(),
        asset_name: release.asset_name.clone(),
        download_url: url,
        size: Some(size),
        sha256: Some("0".repeat(64)),
    };
    let mismatch_root = temp.path().join("digest-root");
    let error = install_prism_release(&mismatch_root, &bad_digest, &mut |_| {}).unwrap_err();
    server.join().unwrap();
    assert!(matches!(error, InstallError::DigestMismatch { .. }));
    assert!(!mismatch_root.join("PrismLauncher").exists());
    assert!(leftover_staging(&mismatch_root).is_empty());

    let (url, server) = serve_once(standard_prism_archive());
    let bad_size = PrismRelease {
        tag: "12.0.0".into(),
        asset_name: release.asset_name,
        download_url: url,
        size: Some(size + 10),
        sha256: None,
    };
    let size_root = temp.path().join("size-root");
    let error = install_prism_release(&size_root, &bad_size, &mut |_| {}).unwrap_err();
    server.join().unwrap();
    assert!(matches!(error, InstallError::SizeMismatch { .. }));
    assert!(!size_root.join("PrismLauncher").exists());
    assert!(leftover_staging(&size_root).is_empty());
}

#[test]
#[ignore = "downloads the latest Prism Launcher portable archive from GitHub"]
fn installs_latest_prism_from_github() {
    let temp = TempDir::new("install-github");
    let root = temp.path().join("root");
    let mut phases = Vec::new();
    let outcome = install_latest_prism(&root, &mut |phase| phases.push(phase))
        .expect("install latest Prism from GitHub");
    assert!(!outcome.release.is_empty());
    assert!(!outcome.asset.is_empty());
    assert_eq!(outcome.executable, "PrismLauncher");
    assert!(root.join("PrismLauncher/PrismLauncher").is_file());
    assert_eq!(
        fs::read_link(root.join("PrismLauncher/lib")).unwrap(),
        Path::new("shared/lib")
    );
    assert!(!prism_install_needed(&root).unwrap());
    assert!(
        phases
            .iter()
            .any(|phase| matches!(phase, InstallPhase::CheckingRelease))
    );
    assert!(
        phases
            .iter()
            .any(|phase| matches!(phase, InstallPhase::Extracting { .. }))
    );
}
