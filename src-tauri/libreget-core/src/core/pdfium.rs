use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context};
use serde::Serialize;

const PDFIUM_DOWNLOAD_BASE: &str =
    "https://github.com/bblanchon/pdfium-binaries/releases/latest/download";

#[derive(Debug, Clone, Serialize)]
pub struct DependencyVariant {
    pub id: String,
    pub label: String,
    pub recommended: bool,
}

pub fn pdfium_lib_filename() -> &'static str {
    if cfg!(target_os = "windows") {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    }
}

fn default_archive_id() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        return "win-x64";
    }
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    {
        return "win-x86";
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        return "win-arm64";
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        return "mac-x64";
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return "mac-arm64";
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        return "linux-x64";
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        return "linux-arm64";
    }
    #[allow(unreachable_code)]
    "win-x64"
}

pub fn list_variants() -> Vec<DependencyVariant> {
    let default = default_archive_id();
    let make = |id: &str, label: &str| DependencyVariant {
        id: id.to_string(),
        label: label.to_string(),
        recommended: id == default,
    };

    if cfg!(target_os = "windows") {
        vec![
            make("win-x64", "Windows x64 (64-bit)"),
            make("win-x64-v8", "Windows x64 + V8 (com JS, maior)"),
            make("win-x86", "Windows x86 (32-bit)"),
            make("win-arm64", "Windows ARM64"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            make("mac-x64", "macOS x64 (Intel)"),
            make("mac-arm64", "macOS ARM64 (Apple Silicon)"),
            make("mac-univ", "macOS universal"),
        ]
    } else {
        vec![
            make("linux-x64", "Linux x64"),
            make("linux-arm64", "Linux ARM64"),
            make("linux-arm", "Linux ARM (32-bit)"),
            make("linux-musl-x64", "Linux musl x64 (Alpine)"),
            make("linux-musl-arm64", "Linux musl ARM64"),
        ]
    }
}

fn archive_name_for_variant(variant: Option<&str>) -> String {
    let id = variant
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "auto")
        .unwrap_or(default_archive_id());
    if let Some(rest) = id.strip_prefix("win-x64-v8") {
        let _ = rest;
        return "pdfium-v8-win-x64.tgz".to_string();
    }
    format!("pdfium-{}.tgz", id)
}

pub fn pdfium_target_dir() -> Option<PathBuf> {
    let app_data = crate::core::paths::app_data_dir()?;
    Some(app_data.join("plugins").join("study").join("data"))
}

pub fn pdfium_target_path() -> Option<PathBuf> {
    pdfium_target_dir().map(|d| d.join(pdfium_lib_filename()))
}

pub fn pdfium_version_marker_path() -> Option<PathBuf> {
    pdfium_target_dir().map(|d| d.join("pdfium.version"))
}

/// The PDFium library actually in use, and where it came from: `"custom"` for
/// a file the user pointed at, `"managed"` for the one LibreGet downloaded.
///
/// Issue #222: yt-dlp and FFmpeg have honoured the user's own binary since
/// the feature shipped, through `find_tool_with_source`. PDFium never did —
/// only the managed folder was ever checked — so a linked library was
/// recorded and displayed while the status stayed "missing".
pub fn resolve_with_source() -> Option<(PathBuf, &'static str)> {
    if let Some(custom) = crate::core::binary_overrides::get("PDFium") {
        if custom.is_file() {
            return Some((custom, "custom"));
        }
    }
    let managed = pdfium_target_path()?;
    if managed.is_file() {
        return Some((managed, "managed"));
    }
    None
}

/// Path to the PDFium library to load, honouring a custom override.
pub fn resolve_path() -> Option<PathBuf> {
    resolve_with_source().map(|(p, _)| p)
}

pub fn is_installed() -> bool {
    resolve_with_source().is_some()
}

pub fn parse_pdfium_version(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let line = line.trim();
        if let Some(build) = line.strip_prefix("BUILD=") {
            let build = build.trim();
            if !build.is_empty() {
                return Some(build.to_string());
            }
        }
    }
    None
}

pub fn clean_version_marker(raw: &str) -> String {
    if let Some(parsed) = parse_pdfium_version(raw) {
        return parsed;
    }
    if let Some(pos) = raw.find("BUILD=") {
        let slice = &raw[pos + 6..];
        let digits: String = slice.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits;
        }
    }
    let trimmed = raw.trim();
    if let Some((base, _)) = trimmed.split_once('(') {
        let base = base.trim();
        if !base.is_empty() {
            return base.to_string();
        }
    }
    trimmed.to_string()
}

pub fn read_version_marker() -> Option<String> {
    let p = pdfium_version_marker_path()?;
    let s = std::fs::read_to_string(&p).ok()?;
    let cleaned = clean_version_marker(&s);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub async fn ensure_pdfium() -> anyhow::Result<PathBuf> {
    ensure_pdfium_with_variant(None).await
}

pub async fn ensure_pdfium_with_variant(variant: Option<String>) -> anyhow::Result<PathBuf> {
    let target_dir =
        pdfium_target_dir().ok_or_else(|| anyhow!("could not determine app data dir"))?;
    std::fs::create_dir_all(&target_dir)
        .with_context(|| format!("creating pdfium target dir {}", target_dir.display()))?;

    let archive_name = archive_name_for_variant(variant.as_deref());
    let url = format!("{}/{}", PDFIUM_DOWNLOAD_BASE, archive_name);
    let lib_filename = pdfium_lib_filename();
    let target_path = target_dir.join(lib_filename);

    tracing::info!("Downloading pdfium from {}", url);

    // Fail-closed: resolve the asset for this exact (possibly variant-pinned)
    // archive name through the GitHub releases API and require its SHA-256
    // digest to be present and match (`allow_unverified = false`) before
    // anything is extracted.
    let client = crate::core::tools::github::client()?;
    let asset =
        crate::core::tools::github::asset(&client, "bblanchon/pdfium-binaries", None, |name| {
            name == archive_name
        })
        .await?;
    let bytes = crate::core::tools::github::download(
        &client,
        &asset,
        false,
        &crate::core::tools::noop_progress(),
        "pdfium",
    )
    .await?;
    if bytes.len() < 100_000 {
        return Err(anyhow!(
            "Downloaded pdfium archive is too small ({} bytes) — likely an error page",
            bytes.len()
        ));
    }

    let target_path_clone = target_path.clone();
    let target_dir_clone = target_dir.clone();
    let lib_name = lib_filename.to_string();
    let extracted_version =
        tokio::task::spawn_blocking(move || -> anyhow::Result<Option<String>> {
            extract_pdfium_archive(&bytes, &target_path_clone, &target_dir_clone, &lib_name)
        })
        .await
        .map_err(|e| anyhow!("spawn_blocking failed: {}", e))??;

    if let Some(version_marker) = pdfium_version_marker_path() {
        let base = extracted_version.unwrap_or_else(|| "latest".to_string());
        let clean = clean_version_marker(&base);
        let value = format!("{} ({})", clean, archive_name);
        let _ = std::fs::write(&version_marker, value);
    }

    #[cfg(target_os = "macos")]
    {
        let _ = tokio::task::spawn_blocking({
            let p = target_path.clone();
            move || {
                crate::core::process::std_command("xattr")
                    .args(["-d", "com.apple.quarantine"])
                    .arg(&p)
                    .output()
            }
        })
        .await;
    }

    Ok(target_path)
}

pub fn set_pdfium_from_path(source: &Path) -> anyhow::Result<PathBuf> {
    if !source.is_file() {
        return Err(anyhow!("source not a file: {}", source.display()));
    }
    let target_dir =
        pdfium_target_dir().ok_or_else(|| anyhow!("could not determine app data dir"))?;
    std::fs::create_dir_all(&target_dir)
        .with_context(|| format!("creating pdfium target dir {}", target_dir.display()))?;
    let lib_filename = pdfium_lib_filename();
    let target_path = target_dir.join(lib_filename);

    let tmp = target_dir.join(format!(".{}.tmp", lib_filename));
    std::fs::copy(source, &tmp)
        .with_context(|| format!("copying {} → {}", source.display(), tmp.display()))?;
    if target_path.exists() {
        let _ = std::fs::remove_file(&target_path);
    }
    std::fs::rename(&tmp, &target_path)
        .with_context(|| format!("renaming temp to {}", target_path.display()))?;

    if let Some(version_marker) = pdfium_version_marker_path() {
        let label = source
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("custom");
        let value = format!("custom ({})", label);
        let _ = std::fs::write(&version_marker, value);
    }
    Ok(target_path)
}

fn extract_pdfium_archive(
    bytes: &[u8],
    target_path: &std::path::Path,
    target_dir: &std::path::Path,
    lib_filename: &str,
) -> anyhow::Result<Option<String>> {
    let gz = flate2::read::GzDecoder::new(bytes);
    let mut tar_archive = tar::Archive::new(gz);

    let mut found_lib = false;
    let mut version: Option<String> = None;

    for entry in tar_archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        // Zip-slip guard: entry paths are never used as destinations (the
        // lib goes to a fixed temp name in `target_dir`), traversal or
        // `__MACOSX` components are rejected outright, and only regular
        // files are read — symlinks/hardlinks in the archive are skipped.
        if path.components().any(|c| {
            matches!(
                c,
                std::path::Component::ParentDir | std::path::Component::RootDir
            ) || c.as_os_str() == "__MACOSX"
        }) {
            continue;
        }
        if !matches!(
            entry.header().entry_type(),
            tar::EntryType::Regular | tar::EntryType::GNUSparse
        ) {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();

        if file_name == lib_filename {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            let tmp = target_dir.join(format!(".{}.tmp", lib_filename));
            std::fs::write(&tmp, &buf)
                .with_context(|| format!("writing temp pdfium lib {}", tmp.display()))?;
            // Tmp + rename via the shared helper: atomic on unix, `.old`
            // rollback on Windows, and the previous lib survives a failure.
            crate::core::dependencies::replace_managed_binary(&tmp, target_path)
                .with_context(|| format!("moving pdfium to {}", target_path.display()))?;
            found_lib = true;
        } else if file_name == "VERSION" {
            let mut buf = String::new();
            entry.read_to_string(&mut buf)?;
            version = parse_pdfium_version(&buf).or_else(|| {
                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            });
        }
    }

    if !found_lib {
        return Err(anyhow!("{} not found inside pdfium archive", lib_filename));
    }

    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pdfium_version_string() {
        let raw_version_file = "MAJOR=156\nMINOR=0\nBUILD=8076\nPATCH=0\n";
        assert_eq!(
            parse_pdfium_version(raw_version_file),
            Some("8076".to_string())
        );

        let legacy_marker = "MAJOR=156\nMINOR=0\nBUILD=8076\nPATCH=0 (pdfium-win-x64.tgz)";
        assert_eq!(clean_version_marker(legacy_marker), "8076");

        let clean_marker = "8076";
        assert_eq!(clean_version_marker(clean_marker), "8076");

        let archive_marker = "8076 (pdfium-win-x64.tgz)";
        assert_eq!(clean_version_marker(archive_marker), "8076");
    }

    fn temp_test_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "libreget-pdfium-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tar_gz(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(enc);
        for (path, data) in entries {
            let mut header = tar::Header::new_gnu();
            if path.contains("..") {
                let raw = path.as_bytes();
                assert!(raw.len() < 100);
                let dst = &mut header.as_mut_bytes()[..100];
                dst.fill(0);
                dst[..raw.len()].copy_from_slice(raw);
            } else {
                header.set_path(path).unwrap();
            }
            header.set_size(data.len() as u64);
            header.set_cksum();
            builder.append(&header, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn variant_pins_resolve_to_the_matching_archive_name() {
        assert_eq!(
            archive_name_for_variant(Some("win-x64-v8")),
            "pdfium-v8-win-x64.tgz"
        );
        assert_eq!(
            archive_name_for_variant(Some("mac-arm64")),
            "pdfium-mac-arm64.tgz"
        );
        assert_eq!(
            archive_name_for_variant(Some("linux-musl-x64")),
            "pdfium-linux-musl-x64.tgz"
        );
        for fallback in [None, Some(""), Some("auto")] {
            let name = archive_name_for_variant(fallback);
            assert!(
                name.starts_with("pdfium-") && name.ends_with(".tgz"),
                "{name}"
            );
            assert_eq!(name, archive_name_for_variant(None));
        }
    }

    #[test]
    fn extraction_writes_lib_via_tmp_and_reads_version() {
        let dir = temp_test_dir("extract-ok");
        let lib = pdfium_lib_filename();
        let bytes = tar_gz(&[(lib, b"fake-lib"), ("VERSION", b"BUILD=8076\n")]);
        let target = dir.join(lib);
        let version = extract_pdfium_archive(&bytes, &target, &dir, lib).unwrap();
        assert_eq!(version.as_deref(), Some("8076"));
        assert_eq!(std::fs::read(&target).unwrap(), b"fake-lib");
        assert!(!dir.join(format!(".{lib}.tmp")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn traversal_and_symlink_entries_are_never_extracted() {
        let dir = temp_test_dir("extract-traversal");
        let lib = pdfium_lib_filename();
        let target = dir.join(lib);

        // A `../` entry must not land outside the target dir (or anywhere).
        let evil_path = format!("../{lib}");
        let bytes = tar_gz(&[(evil_path.as_str(), b"evil")]);
        assert!(extract_pdfium_archive(&bytes, &target, &dir, lib).is_err());
        assert!(!target.exists());
        assert!(!dir.parent().unwrap().join(lib).exists());

        // A symlink entry masquerading as the lib must be skipped, not followed.
        let enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(enc);
        let mut header = tar::Header::new_gnu();
        header.set_path(lib).unwrap();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_link_name("/etc/passwd").unwrap();
        header.set_size(0);
        header.set_cksum();
        builder.append(&header, std::io::empty()).unwrap();
        let bytes = builder.into_inner().unwrap().finish().unwrap();
        assert!(extract_pdfium_archive(&bytes, &target, &dir, lib).is_err());
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_mismatch_is_fail_closed() {
        // The download path verifies with this helper (via `tools::github`)
        // before extraction; any byte difference must abort the install.
        let pinned = "87e9e231c61305fb571cd18e2fa19f9d95a2f3604bd2214a82153da9bfaebdfa";
        assert!(crate::core::dependencies::integrity::verify_sha256(
            b"tampered archive",
            pinned,
            "pdfium-win-x64.tgz"
        )
        .is_err());
    }
}
