//! Shared tool commands exported to both desktop and mobile runtimes.
//! Output paths are bridged through `VirtualSaveTarget` / `VirtualDirTarget` so
//! Android SAF (`content://`) and MediaStore (`media://`) destinations export cleanly.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use libreget_core::core::tools::ProgressFn;
use tauri::Emitter;

pub mod ai;
pub mod audio;
pub mod bilibili;
pub mod blogs;
pub mod ctf;
pub mod documents;
pub mod downloads;
pub mod images;
pub mod instagram;
pub mod linkedin;
pub mod lists;
pub mod music;
pub mod pdf;
pub mod pinterest;
pub mod reddit;
pub mod speech;
pub mod text;
pub mod tiktok;
pub mod tumblr;
pub mod twitch;
pub mod video;
pub mod vimeo;
pub mod x;
pub mod youtube;

pub(crate) fn progress(app: &tauri::AppHandle) -> ProgressFn {
    let app = app.clone();
    Arc::new(move |p| {
        let _ = app.emit("tool-progress", p);
    })
}

pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn effective_virtual_dest(raw: &str, default_on_empty_mobile: bool) -> Option<String> {
    let trimmed = raw.trim();
    if libreget_core::fs_paths::is_virtual_output_uri(trimmed) {
        Some(trimmed.to_string())
    } else if default_on_empty_mobile && cfg!(target_os = "android") && trimmed.is_empty() {
        Some(libreget_core::fs_paths::ANDROID_MEDIA_DEFAULT_URI.to_string())
    } else {
        None
    }
}

/// Splits `<tree-uri>/<filename.ext>` synthetic paths produced by callers that
/// join a picked SAF tree URI with a filename into `(tree_uri, filename)`.
fn split_tree_child_uri(uri: &str) -> Option<(String, String)> {
    if !uri.to_ascii_lowercase().starts_with("content://") || uri.contains("/document/") {
        return None;
    }
    let tree_idx = uri.find("/tree/")?;
    let after_tree = &uri[tree_idx + 6..];
    let slash_idx = after_tree.find('/')?;
    let tree_uri = uri[..tree_idx + 6 + slash_idx].trim();
    let child_name = after_tree[slash_idx + 1..].trim();
    if tree_uri.is_empty() || child_name.is_empty() {
        return None;
    }
    Some((
        tree_uri.to_string(),
        sanitize_filename::sanitize(child_name),
    ))
}

fn title_stem(path: &Path) -> &str {
    path.file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("output")
}

pub(crate) struct VirtualSaveTarget {
    user_dest: String,
    local_path: PathBuf,
    export_dest_uri: Option<String>,
    document_write_uri: Option<String>,
}

impl VirtualSaveTarget {
    /// Prepares a single-file output destination.
    /// Supports POSIX paths, SAF document URIs (`content://.../document/...`),
    /// SAF `<tree-uri>/<filename>` synthetic paths, `media://...`, and empty
    /// paths on Android (falling back to `media://Downloads/LibreGet`).
    pub(crate) fn prepare(raw_dest: &str, fallback_name: &str) -> Result<Self, String> {
        let trimmed = raw_dest.trim();
        let fallback = if fallback_name.trim().is_empty() {
            "output.bin"
        } else {
            fallback_name.trim()
        };

        if trimmed.is_empty() && cfg!(target_os = "android") {
            let dir = libreget_core::core::tools::temp_dir()
                .join(format!("tool-save-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).map_err(err)?;
            return Ok(Self {
                user_dest: libreget_core::fs_paths::ANDROID_MEDIA_DEFAULT_URI.to_string(),
                local_path: dir.join(fallback),
                export_dest_uri: Some(
                    libreget_core::fs_paths::ANDROID_MEDIA_DEFAULT_URI.to_string(),
                ),
                document_write_uri: None,
            });
        }

        if let Some((tree_uri, child_name)) = split_tree_child_uri(trimmed) {
            let dir = libreget_core::core::tools::temp_dir()
                .join(format!("tool-save-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).map_err(err)?;
            let name = if child_name.is_empty() {
                fallback.to_string()
            } else {
                child_name
            };
            return Ok(Self {
                user_dest: tree_uri.clone(),
                local_path: dir.join(name),
                export_dest_uri: Some(tree_uri),
                document_write_uri: None,
            });
        }

        if libreget_core::fs_paths::is_virtual_output_uri(trimmed) {
            let dir = libreget_core::core::tools::temp_dir()
                .join(format!("tool-save-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).map_err(err)?;
            let is_dir_export = trimmed.to_ascii_lowercase().starts_with("media://")
                || (trimmed.contains("/tree/") && !trimmed.contains("/document/"));
            return Ok(Self {
                user_dest: trimmed.to_string(),
                local_path: dir.join(fallback),
                export_dest_uri: is_dir_export.then(|| trimmed.to_string()),
                document_write_uri: (!is_dir_export).then(|| trimmed.to_string()),
            });
        }

        if let Some(parent) = Path::new(trimmed).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(err)?;
            }
        }
        Ok(Self {
            user_dest: trimmed.to_string(),
            local_path: PathBuf::from(trimmed),
            export_dest_uri: None,
            document_write_uri: None,
        })
    }

    pub(crate) fn is_virtual(&self) -> bool {
        self.export_dest_uri.is_some() || self.document_write_uri.is_some()
    }

    pub(crate) fn local_path(&self) -> &Path {
        &self.local_path
    }

    pub(crate) fn local_str(&self) -> String {
        self.local_path.to_string_lossy().to_string()
    }

    pub(crate) async fn commit(self, _app: &tauri::AppHandle) -> Result<String, String> {
        let out = if let Some(ref dest_uri) = self.export_dest_uri {
            crate::providers::app_hooks()
                .post_download_export(
                    &self.local_path,
                    title_stem(&self.local_path),
                    "tools",
                    dest_uri,
                    false,
                )
                .await
                .map(|p| p.to_string_lossy().to_string())
                .ok_or_else(|| "Failed to export file to Android storage".to_string())?
        } else if let Some(ref doc_uri) = self.document_write_uri {
            let bytes = tokio::fs::read(&self.local_path).await.map_err(err)?;
            crate::providers::app_hooks()
                .write_content_uri(doc_uri, &bytes)
                .await?;
            doc_uri.clone()
        } else {
            self.user_dest
        };

        if self.export_dest_uri.is_some() || self.document_write_uri.is_some() {
            if let Some(parent) = self.local_path.parent() {
                let _ = std::fs::remove_dir_all(parent);
            }
        }
        Ok(out)
    }
}

pub(crate) struct VirtualDirTarget {
    virtual_dest: Option<String>,
    local_dir: PathBuf,
}

impl VirtualDirTarget {
    /// Prepares a directory output target.
    /// When `default_on_empty_mobile` is true and `raw_dir` is empty on Android,
    /// stages into temp and exports into `media://Downloads/LibreGet`.
    pub(crate) fn prepare(raw_dir: &str, default_on_empty_mobile: bool) -> Result<Self, String> {
        let virtual_dest = effective_virtual_dest(raw_dir, default_on_empty_mobile);
        let local_dir = if let Some(ref dest) = virtual_dest {
            libreget_core::fs_paths::resolve_local_output_dir(dest)
                .join(format!("tool-dir-{}", uuid::Uuid::new_v4()))
        } else {
            PathBuf::from(raw_dir.trim())
        };
        if !local_dir.as_os_str().is_empty() {
            std::fs::create_dir_all(&local_dir).map_err(err)?;
        }
        Ok(Self {
            virtual_dest,
            local_dir,
        })
    }

    pub(crate) fn is_virtual(&self) -> bool {
        self.virtual_dest.is_some()
    }

    pub(crate) fn local_str(&self) -> String {
        self.local_dir.to_string_lossy().to_string()
    }

    pub(crate) fn dest_label(&self) -> String {
        self.virtual_dest
            .clone()
            .unwrap_or_else(|| self.local_str())
    }

    pub(crate) async fn export_file(&self, _app: &tauri::AppHandle, path: &str) -> String {
        let Some(ref dest_uri) = self.virtual_dest else {
            return path.to_string();
        };
        let p = Path::new(path);
        if !p.is_file() {
            return path.to_string();
        }
        match crate::providers::app_hooks()
            .post_download_export(p, title_stem(p), "tools", dest_uri, false)
            .await
        {
            Some(exported) => exported.to_string_lossy().to_string(),
            None => path.to_string(),
        }
    }

    pub(crate) async fn export_paths(&self, app: &tauri::AppHandle, paths: &mut [String]) {
        if !self.is_virtual() {
            return;
        }
        for p in paths.iter_mut() {
            *p = self.export_file(app, p).await;
        }
    }

    pub(crate) async fn export_opt_path(&self, app: &tauri::AppHandle, path: &mut Option<String>) {
        if !self.is_virtual() {
            return;
        }
        if let Some(p) = path.as_mut() {
            *p = self.export_file(app, p).await;
        }
    }

    /// Recursively exports every file inside the staging directory and returns
    /// a map of `staged_local_path -> exported_uri` so nested result structs can
    /// remap all paths consistently.
    pub(crate) async fn export_all_and_map(
        &self,
        app: &tauri::AppHandle,
    ) -> HashMap<String, String> {
        let mut mapped = HashMap::new();
        if !self.is_virtual() {
            return mapped;
        }
        let mut files = Vec::new();
        collect_files_sorted(&self.local_dir, &mut files);
        for file in files {
            let key = file.to_string_lossy().to_string();
            let exported = self.export_file(app, &key).await;
            mapped.insert(key, exported);
        }
        mapped
    }

    pub(crate) fn cleanup(&self) {
        if self.virtual_dest.is_some() {
            let _ = std::fs::remove_dir_all(&self.local_dir);
        }
    }
}

fn collect_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_files_sorted(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}
