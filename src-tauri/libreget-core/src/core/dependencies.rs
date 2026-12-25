use std::path::PathBuf;
use std::process::Stdio;

use anyhow::anyhow;

pub fn is_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists() || std::env::var("FLATPAK_ID").is_ok()
}

pub fn managed_bin_dir() -> Option<PathBuf> {
    Some(crate::core::paths::app_data_dir()?.join("bin"))
}

/// Verificação de integridade dos binários gerenciados.
///
/// Regra: **fail-closed**. Se a origem publica um hash e ele não confere, ou
/// se o hash esperado não pôde ser obtido de uma origem que sabidamente o
/// publica, o binário é descartado.
pub mod integrity {
    use anyhow::anyhow;

    pub fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect()
    }

    fn is_sha256(candidate: &str) -> bool {
        candidate.len() == 64 && candidate.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// Lê um arquivo estilo `sha256sum`: `<64-hex><espaços>[*]<nome>`.
    /// Linha em branco ou malformada é pulada — não interrompe a busca.
    pub fn parse_sha256sums(text: &str, asset: &str) -> Option<String> {
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
                continue;
            };
            let name = name.trim_start_matches('*');
            if name == asset && is_sha256(hash) {
                return Some(hash.to_lowercase());
            }
        }
        None
    }

    /// Arquivo `.sha256sum` de asset único (o Deno publica um por asset).
    pub fn parse_single_sha256(text: &str) -> Option<String> {
        let first = text.split_whitespace().next()?;
        is_sha256(first).then(|| first.to_lowercase())
    }

    /// `digest` da API de releases do GitHub, no formato `sha256:<hex>`.
    pub fn parse_github_digest(digest: &str) -> Option<String> {
        let hex = digest.trim().strip_prefix("sha256:")?;
        is_sha256(hex).then(|| hex.to_lowercase())
    }

    pub fn verify_sha256(bytes: &[u8], expected: &str, label: &str) -> anyhow::Result<()> {
        let actual = sha256_hex(bytes);
        if actual == expected.to_lowercase() {
            tracing::info!("[integrity] {} verificado (sha256 confere)", label);
            return Ok(());
        }
        Err(anyhow!(
            "{}: hash nao confere — esperado {}, obtido {}. Download descartado.",
            label,
            expected,
            actual
        ))
    }

    /// Busca o hash esperado num arquivo de sums remoto. `Err` quando a origem
    /// publica sums mas não conseguimos obtê-los — o chamador deve abortar.
    pub async fn expected_from_sums_url(
        client: &reqwest::Client,
        sums_url: &str,
        asset: &str,
    ) -> anyhow::Result<String> {
        let response = client
            .get(sums_url)
            .send()
            .await
            .map_err(|e| anyhow!("nao foi possivel buscar {}: {}", sums_url, e))?;
        if !response.status().is_success() {
            return Err(anyhow!(
                "nao foi possivel buscar {}: HTTP {}",
                sums_url,
                response.status()
            ));
        }
        let text = response
            .text()
            .await
            .map_err(|e| anyhow!("corpo ilegivel de {}: {}", sums_url, e))?;
        parse_sha256sums(&text, asset)
            .or_else(|| parse_single_sha256(&text))
            .ok_or_else(|| anyhow!("{} nao esta listado em {}", asset, sums_url))
    }
}

pub fn bin_name(tool: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{}.exe", tool)
    } else {
        tool.to_string()
    }
}

/// Traduz o nome interno da ferramenta para o nome que a UI e o arquivo de
/// overrides usam. `find_tool` recebe "ffmpeg"; a tabela mostra "FFmpeg".
fn override_name(tool: &str) -> &str {
    match tool {
        "ffmpeg" => "FFmpeg",
        "yt-dlp" => "yt-dlp",
        other => other,
    }
}

pub async fn find_tool(tool: &str) -> Option<PathBuf> {
    find_tool_with_source(tool).await.map(|(path, _)| path)
}

/// Like `find_tool` but also returns a source tag: "flatpak", "managed", or "system".
/// Returns `None` if the tool is not found anywhere.
pub async fn find_tool_with_source(tool: &str) -> Option<(PathBuf, &'static str)> {
    // Issue #222. Antes de tudo: o caminho que o usuario escolheu. "custom" e
    // uma origem propria para a tabela de dependencias poder mostrar de onde o
    // binario veio, em vez de mentir "managed".
    if let Some(custom) = crate::core::binary_overrides::get(override_name(tool)) {
        return Some((custom, "custom"));
    }
    // yt-dlp tem resolução própria (zipapp + Python, onefile, PATH) e o
    // resultado fica em cache: rodar `--version` no onefile aqui custava um
    // bootstrap de 12 s a cada abertura da tela de dependências.
    if tool == "yt-dlp" {
        if let Some(path) = crate::core::ytdlp::find_ytdlp_cached().await {
            let managed = managed_bin_dir()
                .map(|d| path.starts_with(&d))
                .unwrap_or(false);
            let source = if cfg!(target_os = "linux") && path.starts_with("/app/bin") {
                "flatpak"
            } else if managed {
                "managed"
            } else {
                "system"
            };
            return Some((path, source));
        }
    }
    let name = bin_name(tool);
    let version_flag = version_flag_for(tool);

    #[cfg(target_os = "linux")]
    {
        let flatpak_path = PathBuf::from("/app/bin").join(&name);
        if flatpak_path.exists() {
            return Some((flatpak_path, "flatpak"));
        }
    }

    // Check managed bin dir
    if let Some(managed_path) = managed_bin_dir().map(|d| d.join(&name)) {
        if managed_path.exists() {
            let check = {
                let managed = managed_path.clone();
                let vf = version_flag.to_string();
                tokio::task::spawn_blocking(move || {
                    crate::core::process::std_command(&managed)
                        .arg(&vf)
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .ok()
                        .filter(|s| s.success())
                })
                .await
                .ok()
                .flatten()
            };
            if check.is_some() {
                return Some((managed_path, "managed"));
            }
        }
    }

    // System PATH
    let result = {
        let name2 = name.clone();
        let vf = version_flag.to_string();
        tokio::task::spawn_blocking(move || {
            crate::core::process::std_command(&name2)
                .arg(&vf)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .ok()
                .filter(|s| s.success())
        })
        .await
        .ok()
        .flatten()
    };

    if result.is_some() {
        let abs = resolve_absolute_path(&name);
        return Some((abs, "system"));
    }

    None
}

/// Resolve a bare binary name to its absolute path via `where` (Windows)
/// or `which` (Unix). Returns the original name as fallback.
pub(crate) fn resolve_absolute_path(bin_name: &str) -> PathBuf {
    let finder = if cfg!(target_os = "windows") {
        "where"
    } else {
        "which"
    };
    if let Ok(output) = crate::core::process::std_command(finder)
        .arg(bin_name)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
    {
        if output.status.success() {
            if let Some(line) = String::from_utf8_lossy(&output.stdout).lines().next() {
                let path = line.trim();
                if !path.is_empty() {
                    return PathBuf::from(path);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        for dir in &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
            let candidate = PathBuf::from(dir).join(bin_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for dir in &["/usr/local/bin", "/usr/bin", "/bin"] {
            let candidate = PathBuf::from(dir).join(bin_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    PathBuf::from(bin_name)
}

fn version_flag_for(tool: &str) -> &'static str {
    match tool {
        "ffmpeg" | "ffprobe" => "-version",
        _ => "--version",
    }
}

/// Read the version string from a tool binary at a known path.
/// This avoids re-running tool discovery when the path is already known.
pub async fn check_version_at_path(path: &std::path::Path, tool: &str) -> Option<String> {
    // `yt-dlp --version` custa um bootstrap inteiro do PyInstaller (72 MB
    // extraídos); com a fila cheia isso levou 13 a 94 s. A versão só muda
    // quando o arquivo muda, então (caminho, mtime) é uma chave segura.
    let mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    let key = (path.to_path_buf(), mtime);
    if let Ok(cache) = version_cache().lock() {
        if let Some(v) = cache.get(&key) {
            return Some(v.clone());
        }
    }
    let version = check_version_at_path_uncached(path, tool).await?;
    if let Ok(mut cache) = version_cache().lock() {
        cache.insert(key, version.clone());
    }
    Some(version)
}

type VersionKey = (PathBuf, Option<std::time::SystemTime>);

fn version_cache() -> &'static std::sync::Mutex<std::collections::HashMap<VersionKey, String>> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<VersionKey, String>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

async fn check_version_at_path_uncached(path: &std::path::Path, tool: &str) -> Option<String> {
    let version_flag = version_flag_for(tool);
    let path = path.to_path_buf();
    let vf = version_flag.to_string();
    let output = tokio::task::spawn_blocking(move || {
        crate::core::ytdlp::ytdlp_std_command(&path)
            .arg(&vf)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
    })
    .await
    .ok()?
    .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout.lines().next().unwrap_or("");

    if tool == "ffmpeg" || tool == "ffprobe" {
        first_line.split_whitespace().nth(2).map(|s| s.to_string())
    } else if tool == "aria2c" {
        first_line.split_whitespace().nth(2).map(|s| s.to_string())
    } else {
        Some(first_line.trim().to_string())
    }
}

pub async fn check_version(tool: &str) -> Option<String> {
    let _timer_start = std::time::Instant::now();
    let path = find_tool(tool).await?;
    let result = check_version_at_path(&path, tool).await;
    tracing::debug!(
        "[perf] check_version({}) took {:?}",
        tool,
        _timer_start.elapsed()
    );
    result
}

pub fn replace_managed_binary(
    temp: &std::path::Path,
    target: &std::path::Path,
) -> anyhow::Result<()> {
    if !target.exists() {
        std::fs::rename(temp, target)
            .map_err(|e| anyhow!("Failed to move {} into place: {}", target.display(), e))?;
        return Ok(());
    }

    if cfg!(windows) {
        let file_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("binary")
            .to_string();
        let old = target.with_file_name(format!("{}.old", file_name));
        let _ = std::fs::remove_file(&old);
        if let Err(e) = std::fs::rename(target, &old) {
            let _ = std::fs::remove_file(temp);
            return Err(anyhow!(
                "{} is in use by another process ({}). Wait for active downloads to finish or cancel them, then try again.",
                file_name,
                e
            ));
        }
        if let Err(e) = std::fs::rename(temp, target) {
            let _ = std::fs::rename(&old, target);
            let _ = std::fs::remove_file(temp);
            return Err(anyhow!("Failed to replace {}: {}", file_name, e));
        }
        let _ = std::fs::remove_file(&old);
        Ok(())
    } else {
        std::fs::rename(temp, target)
            .map_err(|e| anyhow!("Failed to replace {}: {}", target.display(), e))?;
        Ok(())
    }
}

/// Staged filename for a managed binary. On Windows the `.exe` extension is
/// kept (`ffmpeg.exe` -> `ffmpeg.new.exe`) so the staged file stays runnable
/// for the pre-swap health check; elsewhere it is `{name}.new`.
pub(crate) fn staged_file_name(name: &str) -> String {
    if let Some(stem) = name.strip_suffix(".exe") {
        format!("{stem}.new.exe")
    } else {
        format!("{name}.new")
    }
}

fn staged_path(bin_dir: &std::path::Path, name: &str) -> PathBuf {
    bin_dir.join(staged_file_name(name))
}

fn target_name_from_staged(file_name: &str) -> Option<String> {
    if let Some(stem) = file_name.strip_suffix(".new.exe") {
        Some(format!("{stem}.exe"))
    } else {
        file_name.strip_suffix(".new").map(|s| s.to_string())
    }
}

/// Parses a GitHub release download URL into `(repo, tag, asset)`.
/// `.../releases/latest/download/<asset>` yields `tag = None` (the API's
/// `releases/latest` endpoint); `.../releases/download/<tag>/<asset>` yields
/// `Some(tag)` (BtbN's rolling release is literally tagged `latest`).
fn github_release_asset(url: &str) -> Option<(String, Option<String>, String)> {
    let parts: Vec<&str> = url
        .strip_prefix("https://github.com/")?
        .split('/')
        .collect();
    match parts.as_slice() {
        [owner, repo, "releases", "latest", "download", asset] => {
            Some((format!("{owner}/{repo}"), None, asset.to_string()))
        }
        [owner, repo, "releases", "download", tag, asset] => Some((
            format!("{owner}/{repo}"),
            Some(tag.to_string()),
            asset.to_string(),
        )),
        _ => None,
    }
}

/// Downloads a GitHub release asset fail-closed: the SHA-256 digest reported
/// by the releases API must be present and match (`allow_unverified = false`).
async fn download_github_release_asset(url: &str, id: &str) -> anyhow::Result<Vec<u8>> {
    let (repo, tag, name) =
        github_release_asset(url).ok_or_else(|| anyhow!("{url} is not a GitHub release asset"))?;
    let client = crate::core::tools::github::client()?;
    let asset =
        crate::core::tools::github::asset(&client, &repo, tag.as_deref(), |n| n == name).await?;
    crate::core::tools::github::download(
        &client,
        &asset,
        false,
        &crate::core::tools::noop_progress(),
        id,
    )
    .await
}

/// Prepares a staged binary in place (unix chmod, macOS xattr quarantine
/// removal and ad-hoc `codesign -s -`) and runs its version flag. Returns
/// `Err` when the binary does not run, so callers health-check the staged
/// `.new` file before it replaces the working one.
async fn check_staged_binary(path: PathBuf, version_arg: &str) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .await
            .map_err(|e| anyhow!("Could not mark {} as executable: {e}", path.display()))?;
    }
    #[cfg(target_os = "macos")]
    {
        let mac_path = path.clone();
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            crate::core::process::command("xattr")
                .args(["-d", "com.apple.quarantine"])
                .arg(&mac_path)
                .kill_on_drop(true)
                .output(),
        )
        .await;
        let sign_path = path.clone();
        match tokio::time::timeout(
            std::time::Duration::from_secs(15),
            crate::core::process::command("codesign")
                .args(["-s", "-", "-f"])
                .arg(&sign_path)
                .kill_on_drop(true)
                .output(),
        )
        .await
        {
            Ok(Ok(output)) if output.status.success() => {}
            Ok(Ok(output)) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let summary: String = stderr.trim().chars().take(200).collect();
                tracing::warn!(
                    "codesign -s - falhou para {}: status {} stderr: {}",
                    path.display(),
                    output.status,
                    if summary.is_empty() {
                        "(empty)"
                    } else {
                        summary.as_str()
                    }
                );
            }
            Ok(Err(e)) => {
                tracing::warn!("codesign -s - falhou para {}: {e}", path.display());
            }
            Err(_) => {
                tracing::warn!(
                    "codesign -s - falhou para {}: timed out after 15s",
                    path.display()
                );
            }
        }
    }
    let version_arg = version_arg.to_string();
    let run_path = path.clone();
    let status = tokio::time::timeout(std::time::Duration::from_secs(15), async move {
        crate::core::process::command(&run_path)
            .arg(&version_arg)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .status()
            .await
    })
    .await;
    match status {
        Ok(Ok(s)) if s.success() => Ok(()),
        Ok(Ok(s)) => Err(anyhow!(
            "{} does not run on this computer ({s})",
            path.display()
        )),
        Ok(Err(e)) => Err(anyhow!(
            "{} does not run on this computer: {e}",
            path.display()
        )),
        Err(_) => Err(anyhow!("{} timed out on its version check", path.display())),
    }
}

/// Health-checks the staged binary, then moves it over the target. On any
/// failure the staged file is removed and the target is left untouched
/// (`replace_managed_binary` rolls back via `.old` on Windows).
async fn install_staged_binary(
    staged: PathBuf,
    target: &std::path::Path,
    version_arg: &str,
) -> anyhow::Result<()> {
    let installed = match check_staged_binary(staged.clone(), version_arg).await {
        Ok(()) => replace_managed_binary(&staged, target),
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&staged);
    installed
}

fn swap_staged_binaries(bin_dir: &std::path::Path, staged: &[PathBuf]) -> anyhow::Result<()> {
    swap_staged_binaries_with(bin_dir, staged, |from, to| std::fs::rename(from, to))
}

/// Swaps every staged file over its target as a unit: all current targets are
/// first moved to `.old`, then staged files are moved in. Any failure
/// restores every original from `.old` and removes the staged files, so a
/// half-swapped pair (new ffmpeg, old ffprobe) can never be left behind.
fn swap_staged_binaries_with<F>(
    bin_dir: &std::path::Path,
    staged: &[PathBuf],
    mut mover: F,
) -> anyhow::Result<()>
where
    F: FnMut(&std::path::Path, &std::path::Path) -> std::io::Result<()>,
{
    let mut pairs: Vec<(PathBuf, PathBuf, PathBuf, String)> = Vec::new();
    for path in staged {
        if !path.exists() {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| anyhow!("staged file without a name"))?;
        let name = target_name_from_staged(file_name)
            .ok_or_else(|| anyhow!("staged file without a name"))?;
        let target = bin_dir.join(&name);
        let backup = target.with_file_name(format!("{name}.old"));
        pairs.push((path.clone(), target, backup, name));
    }

    let cleanup_staged = |staged: &[PathBuf]| {
        for path in staged {
            let _ = std::fs::remove_file(path);
        }
    };

    let mut backed_up: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (_, target, backup, name) in &pairs {
        if !target.exists() {
            continue;
        }
        let _ = std::fs::remove_file(backup);
        if let Err(e) = mover(target, backup) {
            for (orig, old) in backed_up.iter().rev() {
                let _ = std::fs::rename(old, orig);
            }
            cleanup_staged(staged);
            return Err(anyhow!(
                "{name} is in use by another process ({e}). Wait for active downloads to finish or cancel them, then try again."
            ));
        }
        backed_up.push((target.clone(), backup.clone()));
    }

    let mut swapped: Vec<PathBuf> = Vec::new();
    for (staged_path, target, _, name) in &pairs {
        if let Err(e) = mover(staged_path, target) {
            for done in swapped.iter().rev() {
                let _ = std::fs::remove_file(done);
            }
            for (orig, old) in backed_up.iter().rev() {
                let _ = std::fs::rename(old, orig);
            }
            cleanup_staged(staged);
            return Err(anyhow!("Failed to replace {name}: {e}"));
        }
        swapped.push(target.clone());
    }

    for (_, old) in &backed_up {
        let _ = std::fs::remove_file(old);
    }
    cleanup_staged(staged);
    Ok(())
}

/// True when a zip entry's unix mode marks it as a symlink. Symlink entries
/// are rejected by every zip extraction loop; only regular files are staged.
fn is_zip_symlink(mode: Option<u32>) -> bool {
    mode.map(|m| m & 0o170000 == 0o120000).unwrap_or(false)
}

/// True when a zip entry is exactly the target binary: the entry's basename
/// must equal the target (not merely end with it), `__MACOSX` resource-fork
/// entries and `._` AppleDouble files never match.
fn zip_entry_matches(entry_name: &str, target: &str) -> bool {
    if entry_name.split(['/', '\\']).any(|c| c == "__MACOSX") {
        return false;
    }
    let file_name = entry_name.rsplit(['/', '\\']).next().unwrap_or("");
    !file_name.starts_with("._") && file_name == target
}

pub async fn update_ffmpeg() -> anyhow::Result<PathBuf> {
    if is_flatpak() {
        return Err(anyhow!(
            "FFmpeg is provided by the Flatpak runtime and cannot be updated from inside the app"
        ));
    }
    let path = download_ffmpeg().await?;
    crate::core::ytdlp::reset_ffmpeg_location_cache();
    Ok(path)
}

pub async fn ensure_ffmpeg() -> anyhow::Result<PathBuf> {
    // If FFmpeg is already available (custom override, managed binary, flatpak, or system PATH),
    // return it immediately without redundant downloads.
    if let Some(path) = find_tool("ffmpeg").await {
        return Ok(path);
    }
    if is_flatpak() {
        return Err(anyhow!("FFmpeg not found in Flatpak sandbox"));
    }
    let path = download_ffmpeg().await?;
    crate::core::ytdlp::reset_ffmpeg_location_cache();
    crate::core::ffmpeg::reset_ffmpeg_available_cache();
    Ok(path)
}

async fn download_ffmpeg() -> anyhow::Result<PathBuf> {
    let bin_dir = managed_bin_dir().ok_or_else(|| anyhow!("Could not determine data directory"))?;
    std::fs::create_dir_all(&bin_dir)?;

    let ffmpeg_name = bin_name("ffmpeg");
    let ffprobe_name = bin_name("ffprobe");
    let ffmpeg_target = bin_dir.join(&ffmpeg_name);

    let downloads = ffmpeg_download_urls();

    let client = crate::core::http_client::apply_global_proxy(reqwest::Client::builder())
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    for (url, archive_type) in downloads {
        tracing::info!("Downloading FFmpeg component from {}", url);
        // Fail-closed verification before extraction: GitHub release assets
        // (BtbN on Windows/Linux) are checked against the digest the releases
        // API reports; martin-riedl.de (macOS) against `{final_url}.sha256`.
        let data = if github_release_asset(url).is_some() {
            download_github_release_asset(url, "ffmpeg").await?
        } else {
            let response = client.get(url).send().await?;
            if !response.status().is_success() {
                return Err(anyhow!(
                    "Failed to download FFmpeg from {}: HTTP {}",
                    url,
                    response.status()
                ));
            }
            let final_url = response.url().clone();
            let data = response.bytes().await?.to_vec();
            let asset = final_url
                .path_segments()
                .and_then(|mut p| p.next_back())
                .unwrap_or("")
                .to_string();
            let sums_url = format!("{final_url}.sha256");
            let expected = integrity::expected_from_sums_url(&client, &sums_url, &asset)
                .await
                .map_err(|e| anyhow!("FFmpeg: could not check the download: {e}"))?;
            integrity::verify_sha256(&data, &expected, "FFmpeg")?;
            data
        };

        if data.len() < 1_000_000 {
            return Err(anyhow!(
                "Downloaded file from {} is too small ({}B) — likely an error page",
                url,
                data.len()
            ));
        }

        let temp_path = bin_dir.join(".ffmpeg_download.tmp");
        let temp_clone = temp_path.clone();
        tokio::task::spawn_blocking(move || std::fs::write(&temp_clone, &data))
            .await
            .map_err(|e| anyhow!("spawn_blocking failed: {}", e))??;

        let extracted = match archive_type {
            ArchiveType::Zip => {
                extract_zip_ffmpeg(&temp_path, &bin_dir, &ffmpeg_name, &ffprobe_name).await
            }
            ArchiveType::TarXz => {
                extract_tar_xz_ffmpeg(&temp_path, &bin_dir, &ffmpeg_name, &ffprobe_name).await
            }
        };
        let _ = std::fs::remove_file(&temp_path);
        extracted?;
    }

    // chmod + macOS xattr/codesign and a `-version` health check all run on
    // the staged `.new` binaries first; only a pair that runs is swapped in,
    // as a unit, with `.old` rollback if any move fails.
    let staged: Vec<PathBuf> = [&ffmpeg_name, &ffprobe_name]
        .iter()
        .map(|n| staged_path(&bin_dir, n))
        .collect();
    let staged_check = async {
        for staged_file in &staged {
            if !staged_file.exists() {
                return Err(anyhow!(
                    "FFmpeg binary not found after extraction ({})",
                    staged_file.display()
                ));
            }
            check_staged_binary(staged_file.clone(), "-version").await?;
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    if let Err(e) = staged_check {
        for path in &staged {
            let _ = std::fs::remove_file(path);
        }
        return Err(e);
    }
    swap_staged_binaries(&bin_dir, &staged)?;

    if !ffmpeg_target.exists() {
        return Err(anyhow!("FFmpeg binary not found after extraction"));
    }

    tracing::info!("FFmpeg installed to {}", ffmpeg_target.display());
    Ok(ffmpeg_target)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArchiveType {
    Zip,
    TarXz,
}

fn ffmpeg_download_urls() -> Vec<(&'static str, ArchiveType)> {
    ffmpeg_download_urls_for(std::env::consts::OS, std::env::consts::ARCH)
}

pub(crate) fn ffmpeg_download_urls_for(
    target_os: &str,
    target_arch: &str,
) -> Vec<(&'static str, ArchiveType)> {
    if target_os == "windows" {
        vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            ArchiveType::Zip,
        )]
    } else if target_os == "macos" && target_arch == "aarch64" {
        vec![
            (
                "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffmpeg.zip",
                ArchiveType::Zip,
            ),
            (
                "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffprobe.zip",
                ArchiveType::Zip,
            ),
        ]
    } else if target_os == "macos" {
        // evermeet.cx removed its API (and only ever built for Intel);
        // martin-riedl.de serves both archs and a `{final_url}.sha256`.
        vec![
            (
                "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip",
                ArchiveType::Zip,
            ),
            (
                "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffprobe.zip",
                ArchiveType::Zip,
            ),
        ]
    } else if target_arch == "aarch64" {
        vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            ArchiveType::TarXz,
        )]
    } else {
        vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
            ArchiveType::TarXz,
        )]
    }
}

async fn extract_zip_ffmpeg(
    archive_path: &std::path::Path,
    bin_dir: &std::path::Path,
    ffmpeg_name: &str,
    ffprobe_name: &str,
) -> anyhow::Result<()> {
    let archive_path = archive_path.to_path_buf();
    let bin_dir = bin_dir.to_path_buf();
    let ffmpeg_name = ffmpeg_name.to_string();
    let ffprobe_name = ffprobe_name.to_string();

    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&archive_path)
            .map_err(|e| anyhow!("Failed to open archive: {}", e))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| anyhow!("Failed to open zip: {}", e))?;

        let targets = [ffmpeg_name.as_str(), ffprobe_name.as_str()];

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| anyhow!("Failed to read zip entry: {}", e))?;

            let name = entry.name().to_string();
            // Reject traversal (`enclosed_name` is None), directories and
            // symlink entries; match the exact basename, never `__MACOSX`.
            if entry.is_dir() || entry.enclosed_name().is_none() {
                continue;
            }
            if is_zip_symlink(entry.unix_mode()) {
                continue;
            }
            for target in &targets {
                if zip_entry_matches(&name, target) {
                    let dest = bin_dir.join(staged_file_name(target));
                    let mut out = std::fs::File::create(&dest)?;
                    std::io::copy(&mut entry, &mut out)?;
                    break;
                }
            }
        }

        Ok::<(), anyhow::Error>(())
    })
    .await
    .map_err(|e| anyhow!("Spawn blocking failed: {}", e))??;

    Ok(())
}

async fn extract_tar_xz_ffmpeg(
    archive_path: &std::path::Path,
    bin_dir: &std::path::Path,
    ffmpeg_name: &str,
    ffprobe_name: &str,
) -> anyhow::Result<()> {
    let archive_path = archive_path.to_path_buf();
    let bin_dir = bin_dir.to_path_buf();
    let ffmpeg_name = ffmpeg_name.to_string();
    let ffprobe_name = ffprobe_name.to_string();

    tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(&archive_path)
            .map_err(|e| anyhow!("Failed to open archive: {}", e))?;
        let decompressor = xz2::read::XzDecoder::new(file);
        let mut archive = tar::Archive::new(decompressor);
        let targets = [ffmpeg_name.as_str(), ffprobe_name.as_str()];

        for entry_result in archive
            .entries()
            .map_err(|e| anyhow!("Failed to read tar entries: {}", e))?
        {
            let mut entry = entry_result.map_err(|e| anyhow!("Failed to read tar entry: {}", e))?;
            let path = entry
                .path()
                .map_err(|e| anyhow!("Failed to read entry path: {}", e))?;
            // Only regular files, matched by exact basename, are extracted —
            // to a fixed staged destination, never along the entry's path.
            if !matches!(
                entry.header().entry_type(),
                tar::EntryType::Regular | tar::EntryType::GNUSparse
            ) {
                continue;
            }
            if path.components().any(|c| c.as_os_str() == "__MACOSX") {
                continue;
            }
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            for target in &targets {
                if file_name == *target {
                    let dest = bin_dir.join(staged_file_name(target));
                    let mut out = std::fs::File::create(&dest)?;
                    std::io::copy(&mut entry, &mut out)?;
                    break;
                }
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await
    .map_err(|e| anyhow!("Spawn blocking failed: {}", e))??;
    Ok(())
}

// --- aria2c ---

// --- deno (JS runtime for yt-dlp nsig challenge) ---

/// Ensures a JavaScript runtime is available for yt-dlp's YouTube nsig
/// challenge solver. Checks for any existing runtime first (Node.js, Deno,
/// Bun), then auto-downloads Deno if none is found.
pub async fn ensure_js_runtime() -> Option<PathBuf> {
    // Check system-installed runtimes first.
    for tool in &["deno", "node", "bun"] {
        if let Some(path) = find_tool(tool).await {
            tracing::info!("[dependencies] JS runtime detected: {}", path.display());
            return Some(path);
        }
    }

    // Check well-known install locations on Windows.
    #[cfg(target_os = "windows")]
    {
        if let Some((_runtime, path)) = crate::core::ytdlp::find_windows_js_runtime() {
            tracing::info!("[dependencies] JS runtime detected: {}", path.display());
            return Some(path);
        }
    }

    // No runtime found — download Deno (recommended by yt-dlp, fast, single binary).
    match download_deno().await {
        Ok(path) => {
            crate::core::ytdlp::reset_js_runtime_cache();
            tracing::info!(
                "[dependencies] Deno JS runtime installed: {}",
                path.display()
            );
            Some(path)
        }
        Err(e) => {
            tracing::warn!("Failed to download Deno JS runtime: {}", e);
            None
        }
    }
}

async fn download_deno() -> anyhow::Result<PathBuf> {
    let bin_dir = managed_bin_dir().ok_or_else(|| anyhow!("Could not determine data directory"))?;
    std::fs::create_dir_all(&bin_dir)?;

    let deno_name = bin_name("deno");
    let deno_target = bin_dir.join(&deno_name);

    if deno_target.exists() {
        return Ok(deno_target);
    }

    let url = if cfg!(target_os = "windows") {
        "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "https://github.com/denoland/deno/releases/latest/download/deno-aarch64-apple-darwin.zip"
        } else {
            "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-apple-darwin.zip"
        }
    } else if cfg!(target_arch = "aarch64") {
        "https://github.com/denoland/deno/releases/latest/download/deno-aarch64-unknown-linux-gnu.zip"
    } else {
        "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-unknown-linux-gnu.zip"
    };

    tracing::info!("Downloading Deno JS runtime from {}", url);

    let asset_name = url.rsplit('/').next().unwrap_or("deno.zip");
    let sums_url = format!("{url}.sha256sum");

    let client = crate::core::http_client::apply_global_proxy(reqwest::Client::builder())
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    let expected_sha256 = integrity::expected_from_sums_url(&client, &sums_url, asset_name).await?;

    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        return Err(anyhow!(
            "Failed to download Deno: HTTP {}",
            response.status()
        ));
    }

    let bytes = response.bytes().await?;
    integrity::verify_sha256(&bytes, &expected_sha256, "deno")?;
    let data = bytes.to_vec();
    // Extract to the staged `.new` file (exact basename, no `__MACOSX`); the
    // pre-swap health check in `install_staged_binary` does the unix chmod,
    // macOS xattr + ad-hoc `codesign -s -`, and `--version` before replacing.
    let staged = staged_path(&bin_dir, &deno_name);
    let staged_clone = staged.clone();
    let deno_name_clone = deno_name.clone();

    let extracted = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let cursor = std::io::Cursor::new(&data);
        let mut archive =
            zip::ZipArchive::new(cursor).map_err(|e| anyhow!("Failed to open Deno zip: {}", e))?;

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| anyhow!("Failed to read zip entry: {}", e))?;

            let name = file.name().to_string();
            if file.is_dir() || file.enclosed_name().is_none() {
                continue;
            }
            if is_zip_symlink(file.unix_mode()) {
                continue;
            }
            if zip_entry_matches(&name, &deno_name_clone) {
                let mut out = std::fs::File::create(&staged_clone)?;
                std::io::copy(&mut file, &mut out)?;
                out.sync_all()?;
                return Ok(());
            }
        }

        Err(anyhow!("Deno binary not found after extraction"))
    })
    .await
    .map_err(|e| anyhow!("Spawn blocking failed: {}", e))?;
    if let Err(e) = extracted {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }

    install_staged_binary(staged, &deno_target, "--version").await?;

    tracing::info!("Deno installed to {}", deno_target.display());
    Ok(deno_target)
}

pub async fn ensure_gallerydl() -> Option<PathBuf> {
    if let Some(path) = find_tool("gallery-dl").await {
        return Some(path);
    }

    match download_gallerydl().await {
        Ok(path) => return Some(path),
        Err(e) => tracing::warn!("Failed to download gallery-dl: {}", e),
    }

    None
}

pub async fn update_gallerydl() -> anyhow::Result<PathBuf> {
    if is_flatpak() {
        if let Some((_, "flatpak")) = find_tool_with_source("gallery-dl").await {
            return Err(anyhow!(
                "gallery-dl is provided by the Flatpak runtime and cannot be updated from inside the app"
            ));
        }
    }
    download_gallerydl().await
}

pub async fn download_gallerydl() -> anyhow::Result<PathBuf> {
    let bin_dir = managed_bin_dir().ok_or_else(|| anyhow!("Could not determine data directory"))?;
    std::fs::create_dir_all(&bin_dir)?;

    let target = bin_dir.join(bin_name("gallery-dl"));

    #[cfg(target_os = "windows")]
    let url = "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_windows.exe";
    #[cfg(target_os = "linux")]
    let url = "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_linux";
    #[cfg(target_os = "macos")]
    let url = "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_macos";
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    return Err(anyhow!("gallery-dl nao tem binario para este sistema"));

    // Fail-closed: the release API's SHA-256 digest must be present and
    // match (`allow_unverified = false` inside `download_github_release_asset`).
    let bytes = download_github_release_asset(url, "gallery-dl").await?;
    if bytes.len() < 1_000_000 {
        return Err(anyhow!(
            "Downloaded gallery-dl file is too small ({}B) — likely an error page",
            bytes.len()
        ));
    }

    // Stage `.new`, then chmod + macOS xattr/codesign and the `--version`
    // health check run on the staged file before it replaces the target
    // (with `.old` rollback on rename failure).
    let staged = staged_path(&bin_dir, &bin_name("gallery-dl"));
    let staged_clone = staged.clone();
    let written = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        use std::io::Write;
        let mut out = std::fs::File::create(&staged_clone)?;
        out.write_all(&bytes)?;
        out.sync_all()?;
        Ok(())
    })
    .await
    .map_err(|e| anyhow!("spawn_blocking failed: {}", e))?;
    if let Err(e) = written {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }

    install_staged_binary(staged, &target, "--version").await?;

    tracing::info!("gallery-dl installed to {}", target.display());
    Ok(target)
}

pub async fn ensure_aria2c() -> Option<PathBuf> {
    if let Some(path) = find_tool("aria2c").await {
        return Some(path);
    }

    // Auto-download only on Windows
    #[cfg(target_os = "windows")]
    {
        match download_aria2c().await {
            Ok(path) => return Some(path),
            Err(e) => {
                tracing::warn!("Failed to download aria2c: {}", e);
            }
        }
    }

    None
}

/// Pinned SHA-256 of `aria2-1.37.0-win-64bit-build1.zip` (release-1.37.0).
/// The aria2 project publishes no usable sums file for this asset, so the
/// hash is pinned in-tree and verified fail-closed before extraction.
#[allow(dead_code)]
pub(crate) const ARIA2C_WIN64_ZIP_SHA256: &str =
    "67d015301eef0b612191212d564c5bb0a14b5b9c4796b76454276a4d28d9b288";

#[cfg(target_os = "windows")]
async fn download_aria2c() -> anyhow::Result<PathBuf> {
    let bin_dir = managed_bin_dir().ok_or_else(|| anyhow!("Could not determine data directory"))?;
    std::fs::create_dir_all(&bin_dir)?;

    let aria2c_name = bin_name("aria2c");
    let aria2c_target = bin_dir.join(&aria2c_name);

    let url = "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip";

    let client = crate::core::http_client::apply_global_proxy(reqwest::Client::builder())
        .timeout(std::time::Duration::from_secs(120))
        .build()?;

    let response = client.get(url).send().await?;
    if !response.status().is_success() {
        return Err(anyhow!(
            "Failed to download aria2c: HTTP {}",
            response.status()
        ));
    }

    let bytes = response.bytes().await?;
    // Fail-closed, before extraction: a size check alone is not verification.
    integrity::verify_sha256(&bytes, ARIA2C_WIN64_ZIP_SHA256, "aria2c")?;

    let data = bytes.to_vec();
    // Extract the exact `aria2c.exe` entry to the staged file, health-check
    // `--version` on it, and only then swap it over the target.
    let staged = staged_path(&bin_dir, &aria2c_name);
    let staged_clone = staged.clone();
    let aria2c_name_clone = aria2c_name.clone();

    let extracted = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let cursor = std::io::Cursor::new(&data);
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| anyhow!("Failed to open aria2c zip: {}", e))?;

        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| anyhow!("Failed to read zip entry: {}", e))?;

            let name = file.name().to_string();
            if file.is_dir() || file.enclosed_name().is_none() {
                continue;
            }
            if is_zip_symlink(file.unix_mode()) {
                continue;
            }
            if zip_entry_matches(&name, &aria2c_name_clone) {
                let mut out = std::fs::File::create(&staged_clone)?;
                std::io::copy(&mut file, &mut out)?;
                out.sync_all()?;
                return Ok(());
            }
        }

        Err(anyhow!("aria2c binary not found after extraction"))
    })
    .await
    .map_err(|e| anyhow!("Spawn blocking failed: {}", e))?;
    if let Err(e) = extracted {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }

    install_staged_binary(staged, &aria2c_target, "--version").await?;

    Ok(aria2c_target)
}

#[cfg(test)]
mod integrity_tests {
    use super::integrity::*;

    const VAZIO: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn sha256_de_vetor_conhecido() {
        assert_eq!(sha256_hex(b""), VAZIO);
    }

    #[test]
    fn verify_sha256_recusa_binario_adulterado() {
        assert!(verify_sha256(b"", VAZIO, "t").is_ok());
        assert!(verify_sha256(b"", &VAZIO.to_uppercase(), "t").is_ok());
        let erro = verify_sha256(b"binario trocado", VAZIO, "yt-dlp").unwrap_err();
        assert!(erro.to_string().contains("yt-dlp"));
    }

    #[test]
    fn linha_em_branco_nao_interrompe_a_busca_no_sums() {
        // Regressao: a versao anterior usava `?` dentro do laco, entao a
        // primeira linha vazia ou de um token so abortava a funcao inteira e o
        // asset seguinte nunca era encontrado -> instalacao sem verificacao.
        let sums = format!(
            "\n\ncomentario\n{}  yt-dlp.exe\n\n{}  yt-dlp_macos\n",
            VAZIO,
            "1".repeat(64)
        );
        assert_eq!(
            parse_sha256sums(&sums, "yt-dlp.exe").as_deref(),
            Some(VAZIO)
        );
        assert_eq!(
            parse_sha256sums(&sums, "yt-dlp_macos").as_deref(),
            Some("1".repeat(64).as_str())
        );
        assert_eq!(parse_sha256sums(&sums, "ausente"), None);
    }

    #[test]
    fn sums_aceita_marcador_binario_e_recusa_hash_invalido() {
        let bin = format!("{} *ffmpeg.zip\n", VAZIO);
        assert_eq!(parse_sha256sums(&bin, "ffmpeg.zip").as_deref(), Some(VAZIO));
        assert_eq!(parse_sha256sums("abc  yt-dlp.exe\n", "yt-dlp.exe"), None);
        assert_eq!(
            parse_sha256sums(&format!("{}  yt-dlp.exe\n", "z".repeat(64)), "yt-dlp.exe"),
            None
        );
    }

    #[test]
    fn digest_da_api_do_github() {
        assert_eq!(
            parse_github_digest(&format!("sha256:{}", VAZIO)).as_deref(),
            Some(VAZIO)
        );
        assert_eq!(parse_github_digest(VAZIO), None);
        assert_eq!(parse_github_digest("sha512:abc"), None);
    }

    #[test]
    fn ffmpeg_download_urls_per_target_architecture() {
        use super::*;

        let mac_arm = ffmpeg_download_urls_for("macos", "aarch64");
        assert_eq!(mac_arm.len(), 2);
        assert!(mac_arm[0].0.contains("arm64") && mac_arm[0].0.ends_with("ffmpeg.zip"));
        assert!(mac_arm[1].0.contains("arm64") && mac_arm[1].0.ends_with("ffprobe.zip"));
        assert_eq!(mac_arm[0].1, ArchiveType::Zip);

        let mac_intel = ffmpeg_download_urls_for("macos", "x86_64");
        assert_eq!(mac_intel.len(), 2);
        assert!(mac_intel[0].0.contains("ffmpeg.martin-riedl.de"));
        assert!(mac_intel[0].0.contains("macos/amd64/release/ffmpeg.zip"));
        assert!(mac_intel[1].0.contains("macos/amd64/release/ffprobe.zip"));
        assert!(!mac_intel.iter().any(|(u, _)| u.contains("evermeet.cx")));

        let win = ffmpeg_download_urls_for("windows", "x86_64");
        assert_eq!(win.len(), 1);
        assert!(win[0].0.contains("win64"));
        assert_eq!(win[0].1, ArchiveType::Zip);

        let linux_arm = ffmpeg_download_urls_for("linux", "aarch64");
        assert_eq!(linux_arm.len(), 1);
        assert!(linux_arm[0].0.contains("linuxarm64"));
        assert_eq!(linux_arm[0].1, ArchiveType::TarXz);

        let linux_x64 = ffmpeg_download_urls_for("linux", "x86_64");
        assert_eq!(linux_x64.len(), 1);
        assert!(linux_x64[0].0.contains("linux64"));
        assert_eq!(linux_x64[0].1, ArchiveType::TarXz);
    }

    fn temp_test_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("libreget-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn github_release_urls_resolve_to_repo_tag_and_asset() {
        use super::*;
        assert_eq!(
            github_release_asset(
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
            ),
            Some((
                "BtbN/FFmpeg-Builds".to_string(),
                Some("latest".to_string()),
                "ffmpeg-master-latest-win64-gpl.zip".to_string()
            ))
        );
        assert_eq!(
            github_release_asset(
                "https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_linux"
            ),
            Some((
                "gdl-org/builds".to_string(),
                None,
                "gallery-dl_linux".to_string()
            ))
        );
        assert_eq!(
            github_release_asset(
                "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip"
            ),
            None
        );
        assert_eq!(
            github_release_asset("https://github.com/gdl-org/builds/releases"),
            None
        );
    }

    #[test]
    fn zip_matching_is_exact_basename_and_skips_macosx_forks() {
        use super::*;
        assert!(zip_entry_matches("ffmpeg", "ffmpeg"));
        assert!(zip_entry_matches("bin/ffmpeg", "ffmpeg"));
        assert!(zip_entry_matches("bin\\ffmpeg.exe", "ffmpeg.exe"));
        assert!(!zip_entry_matches("__MACOSX/._ffmpeg", "ffmpeg"));
        assert!(!zip_entry_matches("bin/__MACOSX/._ffmpeg", "ffmpeg"));
        assert!(!zip_entry_matches("bin/._ffmpeg", "ffmpeg"));
        assert!(!zip_entry_matches("bin/notffmpeg", "ffmpeg"));
        assert!(!zip_entry_matches("ffmpeg.exe", "ffmpeg"));
        assert!(!zip_entry_matches("../ffmpeg", "ffmpeg.exe"));
    }

    #[test]
    fn staged_names_keep_windows_executable_and_derive_targets() {
        use super::*;
        assert_eq!(staged_file_name("ffmpeg"), "ffmpeg.new");
        assert_eq!(staged_file_name("ffmpeg.exe"), "ffmpeg.new.exe");
        assert_eq!(
            target_name_from_staged("ffmpeg.new").as_deref(),
            Some("ffmpeg")
        );
        assert_eq!(
            target_name_from_staged("ffmpeg.exe.new").as_deref(),
            Some("ffmpeg.exe")
        );
        assert_eq!(
            target_name_from_staged("ffmpeg.new.exe").as_deref(),
            Some("ffmpeg.exe")
        );
        assert_eq!(target_name_from_staged("ffmpeg"), None);
    }

    #[test]
    fn failed_second_swap_rolls_back_first_and_cleans_staged() {
        use super::*;
        let dir = temp_test_dir("swap-second");
        let ffmpeg = dir.join("ffmpeg.exe");
        let ffprobe = dir.join("ffprobe.exe");
        let staged_ffmpeg = dir.join("ffmpeg.exe.new");
        let staged_ffprobe = dir.join("ffprobe.exe.new");
        std::fs::write(&ffmpeg, b"old-ffmpeg").unwrap();
        std::fs::write(&ffprobe, b"old-ffprobe").unwrap();
        std::fs::write(&staged_ffmpeg, b"new-ffmpeg").unwrap();
        std::fs::write(&staged_ffprobe, b"new-ffprobe").unwrap();

        let err = swap_staged_binaries_with(
            &dir,
            &[staged_ffmpeg.clone(), staged_ffprobe.clone()],
            |from, to| {
                if from == staged_ffprobe {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "locked",
                    ));
                }
                std::fs::rename(from, to)
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("ffprobe.exe"), "{err}");
        assert_eq!(std::fs::read(&ffmpeg).unwrap(), b"old-ffmpeg");
        assert_eq!(std::fs::read(&ffprobe).unwrap(), b"old-ffprobe");
        assert!(!staged_ffmpeg.exists());
        assert!(!staged_ffprobe.exists());
        assert!(!dir.join("ffmpeg.exe.old").exists());
        assert!(!dir.join("ffprobe.exe.old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_symlink_modes_are_rejected_by_the_shared_guard() {
        use super::*;
        // S_IFLNK (0o120000) with typical 0777 link permissions.
        assert!(is_zip_symlink(Some(0o120777)));
        // Regular file / directory modes and absent unix mode are not links.
        assert!(!is_zip_symlink(Some(0o100755)));
        assert!(!is_zip_symlink(Some(0o40755)));
        assert!(!is_zip_symlink(None));
    }

    #[test]
    fn windows_new_exe_staged_names_roll_back_cleanly() {
        use super::*;
        let dir = temp_test_dir("swap-windows-new-exe");
        let ffmpeg = dir.join("ffmpeg.exe");
        let ffprobe = dir.join("ffprobe.exe");
        // Windows staging keeps the executable extension: `ffmpeg.new.exe`.
        let staged_ffmpeg = dir.join(staged_file_name("ffmpeg.exe"));
        let staged_ffprobe = dir.join(staged_file_name("ffprobe.exe"));
        assert_eq!(staged_ffmpeg.file_name().unwrap(), "ffmpeg.new.exe");
        assert_eq!(staged_ffprobe.file_name().unwrap(), "ffprobe.new.exe");
        std::fs::write(&ffmpeg, b"old-ffmpeg").unwrap();
        std::fs::write(&ffprobe, b"old-ffprobe").unwrap();
        std::fs::write(&staged_ffmpeg, b"new-ffmpeg").unwrap();
        std::fs::write(&staged_ffprobe, b"new-ffprobe").unwrap();

        let err = swap_staged_binaries_with(
            &dir,
            &[staged_ffmpeg.clone(), staged_ffprobe.clone()],
            |from, to| {
                if from == staged_ffprobe {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "locked",
                    ));
                }
                std::fs::rename(from, to)
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("ffprobe.exe"), "{err}");
        assert_eq!(std::fs::read(&ffmpeg).unwrap(), b"old-ffmpeg");
        assert_eq!(std::fs::read(&ffprobe).unwrap(), b"old-ffprobe");
        assert!(!staged_ffmpeg.exists());
        assert!(!staged_ffprobe.exists());
        assert!(!dir.join("ffmpeg.exe.old").exists());
        assert!(!dir.join("ffprobe.exe.old").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_first_backup_keeps_originals_and_cleans_staged() {
        use super::*;
        let dir = temp_test_dir("swap-first");
        let ffmpeg = dir.join("ffmpeg");
        let ffprobe = dir.join("ffprobe");
        let staged_ffmpeg = dir.join("ffmpeg.new");
        let staged_ffprobe = dir.join("ffprobe.new");
        std::fs::write(&ffmpeg, b"old-ffmpeg").unwrap();
        std::fs::write(&ffprobe, b"old-ffprobe").unwrap();
        std::fs::write(&staged_ffmpeg, b"new-ffmpeg").unwrap();
        std::fs::write(&staged_ffprobe, b"new-ffprobe").unwrap();

        let err = swap_staged_binaries_with(
            &dir,
            &[staged_ffmpeg.clone(), staged_ffprobe.clone()],
            |from, to| {
                if from == ffmpeg {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "file in use",
                    ));
                }
                std::fs::rename(from, to)
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("in use"), "{err}");
        assert_eq!(std::fs::read(&ffmpeg).unwrap(), b"old-ffmpeg");
        assert_eq!(std::fs::read(&ffprobe).unwrap(), b"old-ffprobe");
        assert!(!staged_ffmpeg.exists());
        assert!(!staged_ffprobe.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn zip_extraction_skips_macosx_fork_and_matches_exact_names() {
        use super::*;
        use std::io::Write;
        let dir = temp_test_dir("zip-extract");
        let zip_path = dir.join("a.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("ffmpeg", opts).unwrap();
        w.write_all(b"real-ffmpeg").unwrap();
        w.start_file("__MACOSX/._ffmpeg", opts).unwrap();
        w.write_all(b"fork").unwrap();
        w.start_file("bin/ffprobe", opts).unwrap();
        w.write_all(b"real-ffprobe").unwrap();
        w.start_file("bin/notffprobe", opts).unwrap();
        w.write_all(b"junk").unwrap();
        w.finish().unwrap();

        extract_zip_ffmpeg(&zip_path, &dir, "ffmpeg", "ffprobe")
            .await
            .unwrap();
        assert_eq!(
            std::fs::read(dir.join("ffmpeg.new")).unwrap(),
            b"real-ffmpeg"
        );
        assert_eq!(
            std::fs::read(dir.join("ffprobe.new")).unwrap(),
            b"real-ffprobe"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aria2c_pinned_hash_rejects_any_other_bytes() {
        use super::*;
        assert_eq!(
            ARIA2C_WIN64_ZIP_SHA256,
            "67d015301eef0b612191212d564c5bb0a14b5b9c4796b76454276a4d28d9b288"
        );
        let erro =
            verify_sha256(b"not the aria2 zip", ARIA2C_WIN64_ZIP_SHA256, "aria2c").unwrap_err();
        assert!(erro.to_string().contains("aria2c"), "{erro}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn staged_health_check_failure_keeps_the_working_binary() {
        use super::*;
        let dir = temp_test_dir("staged-health");
        let target = dir.join("tool");
        let staged = dir.join("tool.new");
        std::fs::write(&target, b"old").unwrap();
        std::fs::write(&staged, "#!/bin/sh\nexit 1\n").unwrap();

        assert!(install_staged_binary(staged.clone(), &target, "--version")
            .await
            .is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old");
        assert!(!staged.exists());

        std::fs::write(&staged, "#!/bin/sh\necho tool 1.0\n").unwrap();
        install_staged_binary(staged.clone(), &target, "--version")
            .await
            .unwrap();
        assert!(std::fs::read_to_string(&target)
            .unwrap()
            .contains("echo tool"));
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
