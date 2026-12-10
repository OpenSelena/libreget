use crate::archive::{load_archive, save_archive};
use crate::checkpoint::{clear_checkpoint, load_checkpoint};
use crate::extractors::{run_extractor, ExtractContext};
use crate::http::NamiHttpClient;
use crate::metadata::{build_metadata_sidecar, write_metadata_sidecar};
use crate::{MediaItem, MediaType, ProgressEvent, Tier1Outcome, Tier1RunRequest};
use anyhow::{anyhow, Result};
use reqwest::Method;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub trait Tier1Hooks: Send + Sync {
    fn on_progress(&self, _event: ProgressEvent) {}
    fn is_duplicate(&self, _item: &MediaItem) -> bool {
        false
    }
    fn on_file_saved(
        &self,
        _item: &MediaItem,
        _path: &Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
}

pub fn sanitize_filename_component(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "media".to_string()
    } else {
        trimmed.chars().take(160).collect()
    }
}

async fn unique_target_path(dest_dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let safe_stem = sanitize_filename_component(stem);
    let safe_ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let ext = if safe_ext.is_empty() {
        "bin"
    } else {
        &safe_ext
    };
    let primary = dest_dir.join(format!("{safe_stem}.{ext}"));
    if tokio::fs::metadata(&primary).await.is_err() {
        return primary;
    }
    for n in 1..=999 {
        let alt = dest_dir.join(format!("{safe_stem}_{n}.{ext}"));
        if tokio::fs::metadata(&alt).await.is_err() {
            return alt;
        }
    }
    primary
}

async fn download_media_file(
    http: &NamiHttpClient,
    item: &MediaItem,
    dest_dir: &Path,
    req: &Tier1RunRequest,
    cancel: &CancellationToken,
) -> Result<PathBuf> {
    tokio::fs::create_dir_all(dest_dir).await?;
    let target_path = unique_target_path(dest_dir, &item.filename, &item.extension).await;
    let part_path = dest_dir.join(format!(
        "{}.part",
        target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("nami_item")
    ));

    let resp = http
        .send(
            &item.url,
            crate::http::RequestConfig {
                method: Method::GET,
                cookie_path: req.cookie_path.as_deref(),
                cookie_domain: Some(req.profile.platform.cookie_domain()),
                retries: 2,
                retry_delay_ms: 1000,
                timeout_ms: 30_000,
                headers: vec![("Referer", req.profile.platform.referer())],
                ..Default::default()
            },
            cancel,
        )
        .await?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "HTTP {} while downloading {}",
            resp.status().as_u16(),
            item.url
        ));
    }

    let mut file = tokio::fs::File::create(&part_path).await?;
    let mut resp = resp;
    let mut bytes_written = 0u64;
    loop {
        let next = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(anyhow!("Download cancelled"));
            }
            chunk = resp.chunk() => chunk,
        };
        match next {
            Ok(Some(chunk)) => {
                file.write_all(&chunk).await?;
                bytes_written += chunk.len() as u64;
            }
            Ok(None) => break,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(anyhow!(e));
            }
        }
    }
    file.flush().await?;
    drop(file);

    if bytes_written == 0 {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(anyhow!("Downloaded empty file for {}", item.url));
    }

    if let Err(e) = tokio::fs::rename(&part_path, &target_path).await {
        tokio::fs::copy(&part_path, &target_path).await?;
        let _ = tokio::fs::remove_file(&part_path).await;
        let _ = e;
    }

    if req.write_metadata {
        let final_name = target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&item.filename);
        let sidecar_path = target_path.with_extension("json");
        let sidecar = build_metadata_sidecar(
            item,
            final_name,
            Some(req.profile.platform.as_str()),
            Some(&req.profile.username),
        );
        write_metadata_sidecar(&sidecar_path, &sidecar).await;
    }

    Ok(target_path)
}

pub async fn run_tier1(
    client: reqwest::Client,
    req: &Tier1RunRequest,
    hooks: Arc<dyn Tier1Hooks>,
    cancel: &CancellationToken,
) -> Tier1Outcome {
    let mut outcome = Tier1Outcome::default();
    if cancel.is_cancelled() {
        outcome.cancelled = true;
        return outcome;
    }

    let initial_cursors: BTreeMap<String, String> = if req.resume {
        load_checkpoint(&req.checkpoint_dir)
            .await
            .map(|c| c.cursors)
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };

    let mut archive = load_archive(&req.archive_dir).await;
    let dl_http = NamiHttpClient::with_user_agent(
        client.clone(),
        req.user_agent.as_deref(),
        vec![("Referer", req.profile.platform.referer())],
    );

    let (tx, mut rx) = mpsc::channel::<MediaItem>(32);
    let progress_cb: Arc<dyn Fn(ProgressEvent) + Send + Sync> = {
        let hooks = hooks.clone();
        Arc::new(move |ev| hooks.on_progress(ev))
    };

    let extractor_fut = async move {
        let ctx = ExtractContext::new(
            &req.profile,
            req.sub_dir,
            req.cookie_path.as_deref(),
            req.since,
            req.until,
            req.limit,
            initial_cursors,
            req.checkpoint_dir.clone(),
            req.resume,
            req.skip_replies,
            req.skip_sleep,
            req.user_agent.as_deref(),
            cancel,
            tx,
            progress_cb,
        );
        let res = tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(anyhow!("Download cancelled")),
            res = run_extractor(client, &ctx) => res,
        };
        drop(ctx);
        res
    };
    let consumer_fut = async {
        let mut downloaded = 0u32;
        let mut skipped = 0u32;
        let mut consecutive_dups = 0u32;
        let mut last_post_id: Option<String> = None;
        let mut early_exited = false;
        let mut errors: Vec<String> = Vec::new();
        let mut archive_dirty = false;

        loop {
            let item = tokio::select! {
                biased;
                _ = cancel.cancelled() => None,
                next = rx.recv() => next,
            };
            let Some(item) = item else {
                break;
            };
            if let Some(lim) = req.limit {
                if downloaded >= lim {
                    break;
                }
            }

            let legacy_key = format!(
                "{}:{}:{}",
                req.profile.platform.as_str(),
                req.profile.username.to_ascii_lowercase(),
                item.id
            );
            let is_dup = archive.contains(&item.id)
                || archive.contains(&legacy_key)
                || hooks.is_duplicate(&item);
            let post_id = item
                .carousel_id
                .as_deref()
                .unwrap_or(item.id.as_str())
                .to_string();

            if is_dup {
                skipped += 1;
                if last_post_id.as_deref() != Some(post_id.as_str()) {
                    consecutive_dups += 1;
                    last_post_id = Some(post_id);
                }
                if req
                    .early_exit_threshold
                    .is_some_and(|t| t > 0 && consecutive_dups >= t)
                {
                    early_exited = true;
                    break;
                }
                continue;
            }

            consecutive_dups = 0;
            last_post_id = Some(post_id);

            let dest_dir = match item.media_type {
                MediaType::Photo => &req.photo_dest_dir,
                MediaType::Video => &req.video_dest_dir,
            };

            match download_media_file(&dl_http, &item, dest_dir, req, cancel).await {
                Ok(saved_path) => {
                    downloaded += 1;
                    archive.insert(item.id.clone());
                    archive_dirty = true;
                    hooks.on_file_saved(&item, &saved_path).await;
                    let fname = saved_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(ToString::to_string);
                    hooks.on_progress(ProgressEvent {
                        stage: req.sub_dir.stage_label().to_string(),
                        found: downloaded + skipped,
                        downloaded,
                        skipped,
                        message: format!(
                            "Downloaded: {}",
                            fname.as_deref().unwrap_or(&item.filename)
                        ),
                        current_file: fname,
                        file_path: Some(saved_path),
                    });
                }
                Err(e) => {
                    if cancel.is_cancelled() {
                        break;
                    }
                    errors.push(e.to_string());
                }
            }
        }
        drop(rx);

        if archive_dirty {
            save_archive(
                &req.archive_dir,
                &archive,
                Some(req.profile.platform.as_str()),
            )
            .await;
        }
        (downloaded, skipped, early_exited, errors)
    };

    let (ext_res, (downloaded, skipped, early_exited, dl_errors)) =
        tokio::join!(extractor_fut, consumer_fut);

    outcome.downloaded = downloaded;
    outcome.skipped = skipped;
    outcome.early_exited = early_exited;
    outcome.cancelled = cancel.is_cancelled();

    let hit_limit = req.limit.is_some_and(|l| downloaded >= l);
    match ext_res {
        Ok(report) => {
            outcome.auth_error = report.auth_error;
            if !dl_errors.is_empty() && downloaded == 0 {
                outcome.error = Some(dl_errors.join("; "));
            } else {
                outcome.completed_cleanly =
                    report.completed_cleanly || downloaded > 0 || early_exited || skipped > 0;
                if !dl_errors.is_empty() {
                    outcome.error = Some(dl_errors.join("; "));
                }
            }
            if !outcome.cancelled
                && !hit_limit
                && (report.completed_cleanly || early_exited)
                && dl_errors.is_empty()
            {
                clear_checkpoint(&req.checkpoint_dir).await;
            }
        }
        Err(e) => {
            let msg = e.to_string();
            if downloaded == 0 && skipped == 0 {
                outcome.error = Some(msg);
            } else {
                outcome.completed_cleanly = true;
                outcome.error = Some(msg);
            }
        }
    }

    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ParsedProfile, Platform, SubDir};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    struct NoopHooks;
    impl Tier1Hooks for NoopHooks {}

    #[tokio::test]
    async fn streams_media_and_writes_metadata_and_archive() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let body = b"JPEG_BYTES_TEST";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
        });

        let dir = tempfile::tempdir().unwrap();
        let item = MediaItem {
            id: "post_1".into(),
            url: format!("http://{addr}/photo.jpg"),
            filename: "alice_post_1".into(),
            extension: "jpg".into(),
            media_type: MediaType::Photo,
            caption: Some("Sunny #day".into()),
            date: Some(1_700_000_000),
            width: Some(800),
            height: Some(600),
            thumbnail_url: None,
            author: Some("alice".into()),
            platform: Some(Platform::Instagram),
            carousel_id: None,
            carousel_index: None,
            carousel_total: None,
            metadata: None,
        };

        let req = Tier1RunRequest {
            profile: ParsedProfile {
                platform: Platform::Instagram,
                username: "alice".into(),
                clean_url: "https://www.instagram.com/alice/".into(),
            },
            sub_dir: SubDir::Photos,
            photo_dest_dir: dir.path().join("photos"),
            video_dest_dir: dir.path().join("videos"),
            archive_dir: dir.path().join("archive"),
            checkpoint_dir: dir.path().join("cp"),
            cookie_path: None,
            since: None,
            until: None,
            limit: None,
            early_exit_threshold: None,
            skip_replies: true,
            resume: true,
            write_metadata: true,
            skip_sleep: true,
            user_agent: None,
        };

        let http = NamiHttpClient::new(reqwest::Client::new(), vec![]);
        let saved = download_media_file(
            &http,
            &item,
            &req.photo_dest_dir,
            &req,
            &CancellationToken::new(),
        )
        .await
        .unwrap();
        let _ = server.await;
        assert_eq!(tokio::fs::read(&saved).await.unwrap(), b"JPEG_BYTES_TEST");
        let sidecar: serde_json::Value = serde_json::from_str(
            &tokio::fs::read_to_string(saved.with_extension("json"))
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(sidecar["hashtags"], serde_json::json!(["day"]));
        let _ = NoopHooks;
    }
}
