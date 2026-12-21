//! Safe Prism archive extraction, executable discovery and non-destructive target merge.

use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::Archive;

use crate::install::PrismInstallOutcome;
use crate::release::InstallError;
use crate::root::{PRISM_EXECUTABLES, default_prism_dir, detect_prism_executable};

fn io_error(path: &Path, error: std::io::Error) -> InstallError {
    InstallError::Io {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}

fn unsafe_path(path: &Path, reason: impl Into<String>) -> InstallError {
    InstallError::UnsafePath {
        path: path.to_path_buf(),
        reason: reason.into(),
    }
}

pub(crate) fn extract_and_place(
    root: &Path,
    archive: &Path,
    stage_dir: &Path,
    release_tag: &str,
) -> Result<PrismInstallOutcome, InstallError> {
    let tree = stage_dir.join("tree");
    fs::create_dir(&tree).map_err(|error| io_error(&tree, error))?;
    extract_archive(archive, &tree)?;
    let source = find_app_source(&tree)?;
    let prism_dir = default_prism_dir(root);
    let target_exists = match fs::symlink_metadata(&prism_dir) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(unsafe_path(&prism_dir, "PrismLauncher is a symlink"));
        }
        Ok(meta) if meta.is_dir() => true,
        Ok(_) => {
            return Err(unsafe_path(
                &prism_dir,
                "target exists and is not a directory",
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(io_error(&prism_dir, error)),
    };
    if target_exists {
        merge_tree(&source, &prism_dir)?;
    } else {
        fs::rename(&source, &prism_dir).map_err(|error| io_error(&prism_dir, error))?;
    }
    match detect_prism_executable(root) {
        Ok(Some(executable)) => Ok(PrismInstallOutcome {
            release: release_tag.to_string(),
            asset: String::new(),
            executable,
            prism_dir,
            merged: target_exists,
        }),
        Ok(None) => {
            if !target_exists {
                let _ = fs::remove_dir_all(&prism_dir);
            }
            Err(InstallError::NoExecutable(
                PRISM_EXECUTABLES.join("/").to_string(),
            ))
        }
        Err(reason) => {
            if !target_exists {
                let _ = fs::remove_dir_all(&prism_dir);
            }
            Err(unsafe_path(&prism_dir, reason))
        }
    }
}

fn extract_archive(archive: &Path, tree: &Path) -> Result<(), InstallError> {
    let file = File::open(archive).map_err(|error| io_error(archive, error))?;
    let mut tar = Archive::new(GzDecoder::new(file));
    let entries = tar
        .entries()
        .map_err(|error| InstallError::UnsafeArchive(format!("cannot read archive: {error}")))?;
    for entry in entries {
        let mut entry = entry
            .map_err(|error| InstallError::UnsafeArchive(format!("bad archive entry: {error}")))?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir() || kind.is_symlink() || kind.is_hard_link()) {
            return Err(InstallError::UnsafeArchive(
                "archive contains an unsupported special file".into(),
            ));
        }
        let path = entry
            .path()
            .map_err(|error| InstallError::UnsafeArchive(format!("bad archive path: {error}")))?
            .into_owned();
        validate_archive_path(&path)?;
        if kind.is_symlink() {
            let target = entry
                .link_name()
                .map_err(|error| {
                    InstallError::UnsafeArchive(format!("bad symlink target: {error}"))
                })?
                .ok_or_else(|| {
                    InstallError::UnsafeArchive(format!("symlink {} has no target", path.display()))
                })?;
            validate_symlink_target(&path, &target)?;
        } else if kind.is_hard_link() {
            let target = entry
                .link_name()
                .map_err(|error| {
                    InstallError::UnsafeArchive(format!("bad hardlink target: {error}"))
                })?
                .ok_or_else(|| {
                    InstallError::UnsafeArchive(format!(
                        "hardlink {} has no target",
                        path.display()
                    ))
                })?;
            validate_archive_path(&target)?;
        }
        let unpacked = entry.unpack_in(tree).map_err(|error| {
            InstallError::UnsafeArchive(format!("cannot extract {}: {error}", path.display()))
        })?;
        if !unpacked {
            return Err(InstallError::UnsafeArchive(format!(
                "archive entry {} escapes the staging directory",
                path.display()
            )));
        }
    }
    Ok(())
}

fn validate_archive_path(path: &Path) -> Result<(), InstallError> {
    if path.as_os_str().is_empty() {
        return Err(InstallError::UnsafeArchive(
            "archive entry has an empty path".into(),
        ));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(InstallError::UnsafeArchive(format!(
                    "archive path {} escapes the destination",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

fn validate_symlink_target(entry_path: &Path, target: &Path) -> Result<(), InstallError> {
    if target.as_os_str().is_empty() || target.is_absolute() {
        return Err(InstallError::UnsafeArchive(format!(
            "symlink {} has an unsafe target {}",
            entry_path.display(),
            target.display()
        )));
    }
    let mut stack: Vec<std::ffi::OsString> = Vec::new();
    if let Some(parent) = entry_path.parent() {
        for component in parent.components() {
            if let Component::Normal(name) = component {
                stack.push(name.to_os_string());
            }
        }
    }
    for component in target.components() {
        match component {
            Component::Normal(name) => stack.push(name.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.pop().is_none() {
                    return Err(InstallError::UnsafeArchive(format!(
                        "symlink {} target {} escapes the destination",
                        entry_path.display(),
                        target.display()
                    )));
                }
            }
            _ => {
                return Err(InstallError::UnsafeArchive(format!(
                    "symlink {} has an unsafe target {}",
                    entry_path.display(),
                    target.display()
                )));
            }
        }
    }
    Ok(())
}

fn find_prism_executables(tree: &Path) -> Result<Vec<(PathBuf, usize)>, InstallError> {
    let mut matches = Vec::new();
    let mut stack = vec![(tree.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| io_error(&dir, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| io_error(&dir, error))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|error| io_error(&path, error))?;
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push((path, depth + 1));
            } else if meta.is_file() && meta.permissions().mode() & 0o111 != 0 {
                let name = entry.file_name();
                if name
                    .to_str()
                    .is_some_and(|name| PRISM_EXECUTABLES.contains(&name))
                {
                    matches.push((path, depth + 1));
                }
            }
        }
    }
    Ok(matches)
}

fn find_app_source(tree: &Path) -> Result<PathBuf, InstallError> {
    let matches = find_prism_executables(tree)?;
    if matches.is_empty() {
        return Err(InstallError::NoExecutable(
            PRISM_EXECUTABLES.join("/").to_string(),
        ));
    }
    let shallowest = matches.iter().map(|(_, depth)| *depth).min().unwrap_or(1);
    let candidates: Vec<&PathBuf> = matches
        .iter()
        .filter(|(_, depth)| *depth == shallowest)
        .map(|(path, _)| path)
        .collect();
    if candidates.len() != 1 {
        return Err(InstallError::AmbiguousLayout(format!(
            "{} executable candidates at the same depth",
            candidates.len()
        )));
    }
    candidates[0]
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| InstallError::AmbiguousLayout("executable has no parent directory".into()))
}

fn merge_tree(source: &Path, target: &Path) -> Result<(), InstallError> {
    let entries = fs::read_dir(source).map_err(|error| io_error(source, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io_error(source, error))?;
        let src = entry.path();
        let dst = target.join(entry.file_name());
        let src_meta = fs::symlink_metadata(&src).map_err(|error| io_error(&src, error))?;
        let dst_meta = match fs::symlink_metadata(&dst) {
            Ok(meta) => Some(meta),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(io_error(&dst, error)),
        };
        if src_meta.file_type().is_symlink() {
            if dst_meta.is_none() {
                let link = fs::read_link(&src).map_err(|error| io_error(&src, error))?;
                symlink(&link, &dst).map_err(|error| io_error(&dst, error))?;
            }
            continue;
        }
        if src_meta.is_dir() {
            match dst_meta {
                Some(meta) if meta.file_type().is_symlink() => {
                    return Err(unsafe_path(&dst, "existing symlink blocks directory merge"));
                }
                Some(meta) if meta.is_dir() => merge_tree(&src, &dst)?,
                Some(_) => {
                    return Err(unsafe_path(
                        &dst,
                        "existing file blocks directory merge; user file preserved",
                    ));
                }
                None => {
                    fs::create_dir(&dst).map_err(|error| io_error(&dst, error))?;
                    merge_tree(&src, &dst)?;
                    fs::set_permissions(&dst, src_meta.permissions())
                        .map_err(|error| io_error(&dst, error))?;
                }
            }
            continue;
        }
        if src_meta.is_file() {
            match dst_meta {
                Some(meta) if meta.is_dir() => {
                    return Err(unsafe_path(
                        &dst,
                        "existing directory blocks file merge; user directory preserved",
                    ));
                }
                Some(_) => continue,
                None => {
                    fs::copy(&src, &dst).map_err(|error| io_error(&dst, error))?;
                    fs::set_permissions(&dst, src_meta.permissions())
                        .map_err(|error| io_error(&dst, error))?;
                }
            }
            continue;
        }
        return Err(InstallError::UnsafeArchive(format!(
            "unsupported staged entry {}",
            src.display()
        )));
    }
    Ok(())
}
