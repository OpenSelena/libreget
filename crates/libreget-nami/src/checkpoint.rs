use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const CHECKPOINT_FILENAME: &str = ".libreget-nami-checkpoint.json";
const LEGACY_CHECKPOINT_FILENAME: &str = ".open-nami-checkpoint.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractorCheckpoint {
    pub version: u32,
    pub platform: String,
    pub username: String,
    pub updated_at: String,
    pub cursors: BTreeMap<String, String>,
    pub completed: bool,
}

pub async fn load_checkpoint(dest_dir: &Path) -> Option<ExtractorCheckpoint> {
    for name in [CHECKPOINT_FILENAME, LEGACY_CHECKPOINT_FILENAME] {
        let path = dest_dir.join(name);
        let Ok(raw) = tokio::fs::read_to_string(&path).await else {
            continue;
        };
        if let Ok(parsed) = serde_json::from_str::<ExtractorCheckpoint>(&raw) {
            return Some(parsed);
        }
    }
    None
}

pub async fn save_checkpoint(dest_dir: &Path, checkpoint: &ExtractorCheckpoint) {
    let path = dest_dir.join(CHECKPOINT_FILENAME);
    let tmp = dest_dir.join(format!("{CHECKPOINT_FILENAME}.tmp"));
    let Ok(json) = serde_json::to_string_pretty(checkpoint) else {
        return;
    };
    if tokio::fs::create_dir_all(dest_dir).await.is_err() {
        return;
    }
    if tokio::fs::write(&tmp, json).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, &path).await;
    }
}

pub async fn clear_checkpoint(dest_dir: &Path) {
    for name in [CHECKPOINT_FILENAME, LEGACY_CHECKPOINT_FILENAME] {
        let _ = tokio::fs::remove_file(dest_dir.join(name)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn checkpoint_roundtrip_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let mut cursors = BTreeMap::new();
        cursors.insert("timeline".into(), "cursor_abc".into());
        let cp = ExtractorCheckpoint {
            version: 1,
            platform: "instagram".into(),
            username: "natgeo".into(),
            updated_at: "2026-12-08T00:00:00.000Z".into(),
            cursors,
            completed: false,
        };
        save_checkpoint(dir.path(), &cp).await;
        let loaded = load_checkpoint(dir.path()).await.unwrap();
        assert_eq!(loaded, cp);
        clear_checkpoint(dir.path()).await;
        assert!(load_checkpoint(dir.path()).await.is_none());
    }
}
