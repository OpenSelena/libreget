use std::collections::HashSet;
use std::path::Path;

pub const ARCHIVE_FILENAME: &str = ".libreget-nami-archive.json";
const LEGACY_ARCHIVE_FILENAME: &str = ".open-nami-archive.json";
pub const YTDLP_ARCHIVE_FILENAME: &str = "archive_yt-dlp.txt";
pub const TEXT_ARCHIVE_FILENAME: &str = "archive.txt";

pub async fn load_archive(dest_dir: &Path) -> HashSet<String> {
    let mut ids = HashSet::new();

    for name in [ARCHIVE_FILENAME, LEGACY_ARCHIVE_FILENAME] {
        if let Ok(raw) = tokio::fs::read_to_string(dest_dir.join(name)).await {
            if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
                for id in list {
                    if !id.is_empty() {
                        ids.insert(id);
                    }
                }
            }
        }
    }

    for name in [YTDLP_ARCHIVE_FILENAME, TEXT_ARCHIVE_FILENAME] {
        if let Ok(raw) = tokio::fs::read_to_string(dest_dir.join(name)).await {
            for line in raw.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some(last) = trimmed.split_whitespace().last() {
                    if !last.is_empty() {
                        ids.insert(last.to_string());
                    }
                }
            }
        }
    }

    ids
}

fn to_ytdlp_extractor(platform: Option<&str>) -> &'static str {
    match platform.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "x" | "twitter" => "twitter",
        "instagram" => "instagram",
        "tiktok" => "tiktok",
        "facebook" => "facebook",
        _ => "generic",
    }
}

pub async fn save_archive(dest_dir: &Path, archive: &HashSet<String>, platform: Option<&str>) {
    if tokio::fs::create_dir_all(dest_dir).await.is_err() {
        return;
    }

    let mut sorted: Vec<String> = archive.iter().cloned().collect();
    sorted.sort();

    if let Ok(json) = serde_json::to_string(&sorted) {
        let json_path = dest_dir.join(ARCHIVE_FILENAME);
        let tmp = dest_dir.join(format!("{ARCHIVE_FILENAME}.tmp"));
        if tokio::fs::write(&tmp, json).await.is_ok() {
            let _ = tokio::fs::rename(&tmp, &json_path).await;
        }
    }

    let text_content: String = sorted.iter().map(|id| format!("{id}\n")).collect();
    let _ = tokio::fs::write(dest_dir.join(TEXT_ARCHIVE_FILENAME), text_content).await;

    let ytdlp_path = dest_dir.join(YTDLP_ARCHIVE_FILENAME);
    let mut existing_lines = Vec::new();
    let mut existing_ids = HashSet::new();
    if let Ok(raw) = tokio::fs::read_to_string(&ytdlp_path).await {
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            existing_lines.push(line.to_string());
            if !trimmed.starts_with('#') {
                if let Some(last) = trimmed.split_whitespace().last() {
                    existing_ids.insert(last.to_string());
                }
            }
        }
    }

    let extractor = to_ytdlp_extractor(platform);
    for id in &sorted {
        if !existing_ids.contains(id) {
            existing_lines.push(format!("{extractor} {id}"));
            existing_ids.insert(id.clone());
        }
    }
    let ytdlp_content =
        existing_lines.join("\n") + if existing_lines.is_empty() { "" } else { "\n" };
    let tmp = dest_dir.join(format!("{YTDLP_ARCHIVE_FILENAME}.tmp"));
    if tokio::fs::write(&tmp, ytdlp_content).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, &ytdlp_path).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn preserves_existing_two_token_ytdlp_lines() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join(YTDLP_ARCHIVE_FILENAME), "twitter 111\n")
            .await
            .unwrap();

        let mut set = load_archive(dir.path()).await;
        assert!(set.contains("111"));
        set.insert("222".into());
        save_archive(dir.path(), &set, Some("x")).await;

        let out = tokio::fs::read_to_string(dir.path().join(YTDLP_ARCHIVE_FILENAME))
            .await
            .unwrap();
        assert!(out.contains("twitter 111"));
        assert!(out.contains("twitter 222"));
    }
}
