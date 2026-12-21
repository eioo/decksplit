mod common;

use std::fs;
use std::io::Write;
use std::path::Path;

use common::{instance, prism_root, write};
use decksplit_prism::scan_catalog;

fn write_jar(path: &Path, entries: &[(&str, &[u8])], deflate: bool) {
    let mut bytes = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = bytes.len() as u32;
        let method: u16 = if deflate { 8 } else { 0 };
        let compressed = if deflate {
            let mut encoder =
                flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(data).unwrap();
            encoder.finish().unwrap()
        } else {
            data.to_vec()
        };
        let name_bytes = name.as_bytes();
        bytes.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        bytes.extend_from_slice(&20u16.to_le_bytes());
        bytes.extend_from_slice(&0x0800u16.to_le_bytes());
        bytes.extend_from_slice(&method.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(name_bytes);
        bytes.extend_from_slice(&compressed);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = bytes.len() as u32;
    let cd_size = central.len() as u32;
    bytes.extend_from_slice(&central);
    bytes.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&cd_size.to_le_bytes());
    bytes.extend_from_slice(&cd_offset.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    write(path, &bytes);
}

type JarEntries<'a> = (&'a [(&'a str, &'a [u8])], bool);

fn add_instance(root: &Path, id: &str, jar: Option<JarEntries<'_>>) {
    instance(root, id, id, "26.4", "net.fabricmc.fabric-loader");
    if let Some((entries, deflate)) = jar {
        let mods = root
            .join("PrismLauncher/instances")
            .join(id)
            .join("minecraft/mods");
        write_jar(&mods.join("sample.jar"), entries, deflate);
    }
}

#[test]
fn detects_exact_controlify_mod_id_in_supported_metadata_formats() {
    let temp = prism_root("controlify");
    let root = temp.path();
    add_instance(
        root,
        "fabric-real",
        Some((
            &[(
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"controlify","version":"4.1.0"}"#,
            )],
            true,
        )),
    );
    add_instance(
        root,
        "quilt-real",
        Some((
            &[(
                "quilt.mod.json",
                br#"{"schema_version":1,"quilt_loader":{"id":"controlify"}}"#,
            )],
            true,
        )),
    );
    add_instance(
        root,
        "neoforge-table",
        Some((
            &[(
                "META-INF/neoforge.mods.toml",
                b"[[mods]]\nmodId = \"controlify\"\nversion = \"4.1.0\"\n",
            )],
            true,
        )),
    );
    add_instance(
        root,
        "neoforge-inline",
        Some((
            &[(
                "META-INF/neoforge.mods.toml",
                br#"mods = [{modId = 'other', version = '1'}]
dependencies.other = [{modId = 'controlify', type = 'required'}]
"#,
            )],
            false,
        )),
    );
    add_instance(
        root,
        "neoforge-inline-real",
        Some((
            &[(
                "META-INF/neoforge.mods.toml",
                br#"mods = [{modId = 'controlify', version = '4.1.0', displayName = 'Controlify'}]
dependencies.controlify = [{modId = 'minecraft', type = 'required'}]
"#,
            )],
            false,
        )),
    );
    add_instance(
        root,
        "fabric-addon-only",
        Some((
            &[(
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"controlify_addon"}"#,
            )],
            true,
        )),
    );
    add_instance(
        root,
        "disabled-jar",
        Some((
            &[("META-INF/mods.toml", b"[[mods]]\nmodId = \"controlify\"\n")],
            true,
        )),
    );
    let disabled_dir = root.join("PrismLauncher/instances/disabled-jar/minecraft/mods");
    fs::rename(
        disabled_dir.join("sample.jar"),
        disabled_dir.join("sample.jar.disabled"),
    )
    .unwrap();
    instance(
        root,
        "no-mods",
        "no-mods",
        "26.4",
        "net.fabricmc.fabric-loader",
    );

    let scan = scan_catalog(root).expect("catalog scan");
    let status = |id: &str| {
        scan.packs
            .iter()
            .find(|pack| pack.id == id)
            .and_then(|pack| pack.controlify)
    };
    assert_eq!(status("fabric-real"), Some(true));
    assert_eq!(status("quilt-real"), Some(true));
    assert_eq!(status("neoforge-table"), Some(true));
    assert_eq!(status("neoforge-inline"), Some(false));
    assert_eq!(status("neoforge-inline-real"), Some(true));
    assert_eq!(status("fabric-addon-only"), Some(false));
    assert_eq!(status("disabled-jar"), Some(false));
    assert_eq!(status("no-mods"), None);
}
