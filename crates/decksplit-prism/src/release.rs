//! Prism Launcher GitHub release parsing and stable x86-64 portable asset selection.

use std::fmt;
use std::path::PathBuf;

pub const RELEASES_URL: &str =
    "https://api.github.com/repos/PrismLauncher/PrismLauncher/releases?per_page=30";
pub const DOWNLOAD_ORIGIN: &str =
    "https://github.com/PrismLauncher/PrismLauncher/releases/download/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrismRelease {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
    pub size: Option<u64>,
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    Network(String),
    InvalidReleaseJson(String),
    NoStableRelease,
    AmbiguousAssets(String),
    InvalidAsset(String),
    AlreadyInstalled(PathBuf),
    UnsafePath { path: PathBuf, reason: String },
    Io { path: PathBuf, reason: String },
    UnsafeArchive(String),
    NoExecutable(String),
    AmbiguousLayout(String),
    SizeMismatch { expected: u64, actual: u64 },
    DigestMismatch { expected: String, actual: String },
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(reason) => write!(formatter, "GitHub download failed: {reason}"),
            Self::InvalidReleaseJson(reason) => {
                write!(formatter, "GitHub release list is not valid JSON: {reason}")
            }
            Self::NoStableRelease => write!(
                formatter,
                "No stable x86-64 Linux Prism Launcher portable archive was found in GitHub releases"
            ),
            Self::AmbiguousAssets(tag) => write!(
                formatter,
                "Multiple Linux portable Prism Launcher archives were found for release {tag}"
            ),
            Self::InvalidAsset(reason) => {
                write!(formatter, "Invalid Prism Launcher release asset: {reason}")
            }
            Self::AlreadyInstalled(path) => write!(
                formatter,
                "Prism Launcher is already present at {}",
                path.display()
            ),
            Self::UnsafePath { path, reason } => {
                write!(
                    formatter,
                    "Unsafe Prism install path {}: {reason}",
                    path.display()
                )
            }
            Self::Io { path, reason } => {
                write!(formatter, "Cannot access {}: {reason}", path.display())
            }
            Self::UnsafeArchive(reason) => {
                write!(formatter, "Unsafe Prism archive: {reason}")
            }
            Self::NoExecutable(names) => write!(
                formatter,
                "No executable {names} was found in the Prism archive"
            ),
            Self::AmbiguousLayout(reason) => {
                write!(formatter, "Ambiguous Prism archive layout: {reason}")
            }
            Self::SizeMismatch { expected, actual } => write!(
                formatter,
                "Downloaded archive size mismatch: expected {expected} bytes, got {actual}"
            ),
            Self::DigestMismatch { expected, actual } => write!(
                formatter,
                "Downloaded archive SHA-256 mismatch: expected {expected}, got {actual}"
            ),
        }
    }
}

impl std::error::Error for InstallError {}

pub fn valid_stable_tag(tag: &str) -> bool {
    if tag.is_empty() || tag.contains("999999") {
        return false;
    }
    let core = tag.strip_prefix('v').unwrap_or(tag);
    let (numbers, suffix) = match core.split_once('-') {
        Some((numbers, suffix)) => (numbers, Some(suffix)),
        None => (core, None),
    };
    let mut parts = numbers.split('.');
    let mut count = 0usize;
    for part in parts.by_ref() {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        count += 1;
    }
    if count < 2 {
        return false;
    }
    match suffix {
        Some(suffix) => {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
        }
        None => true,
    }
}

pub fn matches_prism_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("prismlauncher-linux-") else {
        return false;
    };
    let rest = rest.strip_prefix("x86_64-").unwrap_or(rest);
    rest.starts_with("qt6-portable-") && rest.ends_with(".tar.gz")
}

fn parse_sha256_digest(value: &str) -> Result<String, InstallError> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(InstallError::InvalidAsset(format!(
            "unsupported digest format {value:?}"
        )));
    };
    if hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(InstallError::InvalidAsset(format!(
            "malformed sha256 digest {value:?}"
        )));
    }
    Ok(hex.to_ascii_lowercase())
}

/// Parse GitHub's releases JSON and select the newest stable x86-64 Linux Qt6 portable tarball.
pub fn select_latest_release(body: &str) -> Result<PrismRelease, InstallError> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| InstallError::InvalidReleaseJson(error.to_string()))?;
    let releases = value
        .as_array()
        .ok_or_else(|| InstallError::InvalidReleaseJson("expected an array of releases".into()))?;
    for release in releases {
        let Some(object) = release.as_object() else {
            continue;
        };
        if object.get("draft").and_then(serde_json::Value::as_bool) == Some(true)
            || object
                .get("prerelease")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
        {
            continue;
        }
        let Some(tag) = object.get("tag_name").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if !valid_stable_tag(tag) {
            continue;
        }
        let Some(assets) = object.get("assets").and_then(serde_json::Value::as_array) else {
            continue;
        };
        let matches: Vec<&serde_json::Value> = assets
            .iter()
            .filter(|asset| {
                asset
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(matches_prism_asset)
            })
            .collect();
        match matches.len() {
            0 => continue,
            count if count > 1 => {
                return Err(InstallError::AmbiguousAssets(tag.to_string()));
            }
            _ => {}
        }
        let asset = matches[0];
        let name = asset
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| InstallError::InvalidAsset("asset name is missing".into()))?;
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
            || name.contains('\0')
        {
            return Err(InstallError::InvalidAsset(format!(
                "unsafe asset filename {name:?}"
            )));
        }
        let url = asset
            .get("browser_download_url")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| InstallError::InvalidAsset("download URL is missing".into()))?;
        if !url.starts_with(DOWNLOAD_ORIGIN) {
            return Err(InstallError::InvalidAsset(format!(
                "unexpected download origin in {url:?}"
            )));
        }
        let size = match asset.get("size") {
            None | Some(serde_json::Value::Null) => None,
            Some(value) => match value.as_u64() {
                Some(0) | None => {
                    return Err(InstallError::InvalidAsset("invalid asset size".into()));
                }
                Some(size) => Some(size),
            },
        };
        let sha256 = match asset.get("digest") {
            None | Some(serde_json::Value::Null) => None,
            Some(value) => match value.as_str() {
                Some("") => None,
                Some(digest) => Some(parse_sha256_digest(digest)?),
                None => {
                    return Err(InstallError::InvalidAsset(
                        "asset digest is not a string".into(),
                    ));
                }
            },
        };
        return Ok(PrismRelease {
            tag: tag.to_string(),
            asset_name: name.to_string(),
            download_url: url.to_string(),
            size,
            sha256,
        });
    }
    Err(InstallError::NoStableRelease)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, assets: Vec<serde_json::Value>) -> serde_json::Value {
        json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": false,
            "assets": assets,
        })
    }

    fn asset(name: &str, size: u64) -> serde_json::Value {
        json!({
            "name": name,
            "size": size,
            "digest": format!("sha256:{}", "a".repeat(64)),
            "browser_download_url": format!(
                "https://github.com/PrismLauncher/PrismLauncher/releases/download/12.0.0/{name}"
            ),
        })
    }

    #[test]
    fn selects_newest_stable_x86_64_portable_asset() {
        let mut prerelease = release(
            "13.0.0-rc.1",
            vec![asset(
                "PrismLauncher-Linux-Qt6-Portable-13.0.0-rc.1.tar.gz",
                10,
            )],
        );
        prerelease["prerelease"] = json!(true);
        let mut draft = release(
            "13.0.0",
            vec![asset("PrismLauncher-Linux-Qt6-Portable-13.0.0.tar.gz", 10)],
        );
        draft["draft"] = json!(true);
        let releases = json!([
            release(
                "999999.0.0",
                vec![asset(
                    "PrismLauncher-Linux-Qt6-Portable-999999.0.0.tar.gz",
                    10
                )]
            ),
            draft,
            prerelease,
            release(
                "12.1.0",
                vec![
                    asset("PrismLauncher-Linux-aarch64-Qt6-Portable-12.1.0.tar.gz", 10),
                    asset("PrismLauncher-Linux-Qt6-Portable-12.1.0.AppImage", 10),
                    asset("PrismLauncher-Linux-Qt6-Portable-12.1.0.zip", 10),
                ]
            ),
            release(
                "12.0.0",
                vec![
                    asset("PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz", 54091075),
                    asset(
                        "PrismLauncher-Linux-aarch64-Qt6-Portable-12.0.0.tar.gz",
                        50000000
                    ),
                ]
            ),
        ]);
        let parsed = select_latest_release(&releases.to_string()).unwrap();
        assert_eq!(parsed.tag, "12.0.0");
        assert_eq!(
            parsed.asset_name,
            "PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz"
        );
        assert_eq!(parsed.size, Some(54091075));
        assert_eq!(parsed.sha256, Some("a".repeat(64)));
        assert!(
            parsed
                .download_url
                .ends_with("/12.0.0/PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz")
        );
    }

    #[test]
    fn accepts_legacy_x86_64_name_and_falls_through_empty_releases() {
        let releases = json!([
            release("12.2.0", vec![asset("PrismLauncher-Linux-arm64.tar.gz", 1)]),
            release(
                "12.1.0",
                vec![asset(
                    "PrismLauncher-Linux-x86_64-Qt6-Portable-12.1.0.tar.gz",
                    123
                )]
            ),
        ]);
        let parsed = select_latest_release(&releases.to_string()).unwrap();
        assert_eq!(parsed.tag, "12.1.0");
        assert_eq!(parsed.size, Some(123));
    }

    #[test]
    fn rejects_ambiguous_assets_bad_origin_malformed_digest_and_unsafe_name() {
        let ambiguous = json!([release(
            "12.0.0",
            vec![
                asset("PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz", 1),
                asset("PrismLauncher-Linux-x86_64-Qt6-Portable-12.0.0.tar.gz", 1),
            ]
        )]);
        assert!(matches!(
            select_latest_release(&ambiguous.to_string()),
            Err(InstallError::AmbiguousAssets(_))
        ));

        let mut bad_origin = asset("PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz", 1);
        bad_origin["browser_download_url"] = json!("https://example.com/evil.tar.gz");
        assert!(matches!(
            select_latest_release(&json!([release("12.0.0", vec![bad_origin])]).to_string()),
            Err(InstallError::InvalidAsset(_))
        ));

        let mut bad_digest = asset("PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz", 1);
        bad_digest["digest"] = json!("md5:deadbeef");
        assert!(matches!(
            select_latest_release(&json!([release("12.0.0", vec![bad_digest])]).to_string()),
            Err(InstallError::InvalidAsset(_))
        ));

        let mut unsafe_name = asset("PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz", 1);
        unsafe_name["name"] = json!("PrismLauncher-Linux-Qt6-Portable-evil/name.tar.gz");
        assert!(matches!(
            select_latest_release(&json!([release("12.0.0", vec![unsafe_name])]).to_string()),
            Err(InstallError::InvalidAsset(_))
        ));

        assert!(matches!(
            select_latest_release("{}"),
            Err(InstallError::InvalidReleaseJson(_))
        ));
        assert!(matches!(
            select_latest_release("[]"),
            Err(InstallError::NoStableRelease)
        ));
    }

    #[test]
    fn stable_tag_rules_match_legacy_shape() {
        for tag in ["12.0.0", "v9.0", "12.0.0-rc.1"] {
            assert!(valid_stable_tag(tag), "{tag}");
        }
        for tag in [
            "12",
            "latest",
            "v",
            "12.0.0+build",
            "999999.0.0",
            "12.0-beta-1",
        ] {
            assert!(!valid_stable_tag(tag), "{tag}");
        }
    }
}
