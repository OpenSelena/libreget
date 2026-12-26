use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use grammers_client::grammers_tl_types as tl;
use grammers_client::Client;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

pub struct MediaLocation {
    pub location: tl::enums::InputFileLocation,
    pub size: u64,
    pub dc_id: i32,
    pub mime_type: String,
}

pub fn media_to_location(media: &tl::enums::MessageMedia) -> Option<MediaLocation> {
    match media {
        tl::enums::MessageMedia::Document(doc_media) => {
            let doc = match doc_media.document.as_ref()? {
                tl::enums::Document::Document(d) => d,
                tl::enums::Document::Empty(_) => return None,
            };
            let location = tl::enums::InputFileLocation::InputDocumentFileLocation(
                tl::types::InputDocumentFileLocation {
                    id: doc.id,
                    access_hash: doc.access_hash,
                    file_reference: doc.file_reference.clone(),
                    thumb_size: String::new(),
                },
            );
            Some(MediaLocation {
                location,
                size: u64::try_from(doc.size).unwrap_or(0),
                dc_id: doc.dc_id,
                mime_type: doc.mime_type.clone(),
            })
        }
        tl::enums::MessageMedia::Photo(photo_media) => {
            let photo = match photo_media.photo.as_ref()? {
                tl::enums::Photo::Photo(p) => p,
                tl::enums::Photo::Empty(_) => return None,
            };
            let largest = photo
                .sizes
                .iter()
                .filter_map(|s| match s {
                    tl::enums::PhotoSize::Size(ps) => Some(ps),
                    _ => None,
                })
                .max_by_key(|ps| ps.size)?;

            let location = tl::enums::InputFileLocation::InputPhotoFileLocation(
                tl::types::InputPhotoFileLocation {
                    id: photo.id,
                    access_hash: photo.access_hash,
                    file_reference: photo.file_reference.clone(),
                    thumb_size: largest.r#type.clone(),
                },
            );
            Some(MediaLocation {
                location,
                size: u64::try_from(largest.size).unwrap_or(0),
                dc_id: photo.dc_id,
                mime_type: "image/jpeg".to_string(),
            })
        }
        _ => None,
    }
}

fn extract_messages(result: tl::enums::messages::Messages) -> Vec<tl::enums::Message> {
    match result {
        tl::enums::messages::Messages::Messages(m) => m.messages,
        tl::enums::messages::Messages::Slice(m) => m.messages,
        tl::enums::messages::Messages::ChannelMessages(m) => m.messages,
        tl::enums::messages::Messages::NotModified(_) => vec![],
    }
}

pub async fn fetch_raw_media(
    client: &Client,
    chat_id: i64,
    access_hash: i64,
    is_channel: bool,
    message_id: i32,
) -> anyhow::Result<(tl::enums::MessageMedia, i32)> {
    let msg_input = vec![tl::enums::InputMessage::Id(tl::types::InputMessageId {
        id: message_id,
    })];

    let raw_messages = if is_channel {
        let request = tl::functions::channels::GetMessages {
            channel: tl::enums::InputChannel::Channel(tl::types::InputChannel {
                channel_id: chat_id,
                access_hash,
            }),
            id: msg_input,
        };
        let result = client
            .invoke(&request)
            .await
            .map_err(|e| anyhow::anyhow!("channels.getMessages: {}", e))?;
        extract_messages(result)
    } else {
        let request = tl::functions::messages::GetMessages { id: msg_input };
        let result = client
            .invoke(&request)
            .await
            .map_err(|e| anyhow::anyhow!("messages.getMessages: {}", e))?;
        extract_messages(result)
    };

    let raw_msg = raw_messages
        .into_iter()
        .find_map(|m| match m {
            tl::enums::Message::Message(msg) => Some(msg),
            _ => None,
        })
        .ok_or_else(|| anyhow::anyhow!("Message {} not found", message_id))?;

    let raw_media = raw_msg
        .media
        .ok_or_else(|| anyhow::anyhow!("Message {} has no media", message_id))?;

    Ok((raw_media, raw_msg.date))
}

const MAX_CHUNK_SIZE: i32 = 512 * 1024;
const FILE_MIGRATE_ERROR: i32 = 303;
const PARALLEL_WORKERS: usize = 4;
const RESUME_THRESHOLD_BYTES: u64 = 1024 * 1024;
const MAX_CHUNK_ATTEMPTS: u32 = 8;

fn auth_copied_dcs() -> &'static Arc<Mutex<Vec<i32>>> {
    static INSTANCE: OnceLock<Arc<Mutex<Vec<i32>>>> = OnceLock::new();
    INSTANCE.get_or_init(|| Arc::new(Mutex::new(Vec::new())))
}

pub async fn clear_auth_copied_dcs() {
    let mut copied = auth_copied_dcs().lock().await;
    copied.clear();
}

async fn ensure_auth_on_dc(client: &Client, target_dc_id: i32) -> anyhow::Result<()> {
    {
        let copied = auth_copied_dcs().lock().await;
        if copied.contains(&target_dc_id) {
            return Ok(());
        }
    }

    let home_dc = super::auth::get_home_dc();
    if target_dc_id == home_dc {
        let mut copied = auth_copied_dcs().lock().await;
        if !copied.contains(&target_dc_id) {
            copied.push(target_dc_id);
        }
        return Ok(());
    }

    tracing::info!("[tg-dl] copying auth to DC {}", target_dc_id);

    match client
        .invoke(&tl::functions::auth::ExportAuthorization {
            dc_id: target_dc_id,
        })
        .await
    {
        Ok(tl::enums::auth::ExportedAuthorization::Authorization(exported)) => {
            let _: tl::enums::auth::Authorization = client
                .invoke_in_dc(
                    target_dc_id,
                    &tl::functions::auth::ImportAuthorization {
                        id: exported.id,
                        bytes: exported.bytes,
                    },
                )
                .await
                .map_err(|e| {
                    anyhow::anyhow!("ImportAuthorization on DC {}: {}", target_dc_id, e)
                })?;

            let mut copied = auth_copied_dcs().lock().await;
            if !copied.contains(&target_dc_id) {
                copied.push(target_dc_id);
            }

            tracing::info!("[tg-dl] auth copied to DC {} successfully", target_dc_id);
            Ok(())
        }
        Err(e) => {
            let err_str = e.to_string();
            if err_str.contains("DC_ID_INVALID") {
                tracing::warn!(
                    "[tg-dl] ExportAuthorization returned DC_ID_INVALID for DC {}, treating as home DC",
                    target_dc_id
                );
                super::auth::set_home_dc(target_dc_id);
                let mut copied = auth_copied_dcs().lock().await;
                if !copied.contains(&target_dc_id) {
                    copied.push(target_dc_id);
                }
                Ok(())
            } else {
                Err(anyhow::anyhow!(
                    "ExportAuthorization to DC {}: {}",
                    target_dc_id,
                    e
                ))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Chunk math (pure helpers, exercised by the unit tests below)
// ---------------------------------------------------------------------------

/// Number of chunks needed to cover `total` bytes at `chunk_size` each.
fn chunk_count(total: u64, chunk_size: u64) -> u64 {
    if total == 0 || chunk_size == 0 {
        0
    } else {
        total.div_ceil(chunk_size)
    }
}

/// Byte range `[start, end)` a chunk occupies, clamped to `total` so a
/// write can never run past the declared file size.
fn chunk_range(index: u64, total: u64, chunk_size: u64) -> (u64, u64) {
    if chunk_size == 0 {
        return (0, 0);
    }
    let start = index.saturating_mul(chunk_size).min(total);
    let end = start.saturating_add(chunk_size).min(total);
    (start, end)
}

fn expected_chunk_len(index: u64, total: u64, chunk_size: u64) -> u64 {
    let (start, end) = chunk_range(index, total, chunk_size);
    end.saturating_sub(start)
}

// ---------------------------------------------------------------------------
// `.chunks` sidecar manifest
//
// Binary layout (all integers little-endian):
//   magic        [u8; 8]  "LGCHNK01"
//   version      u32      MANIFEST_VERSION
//   file_size    u64
//   chunk_size   u64
//   dc_id        i64
//   chunk_count  u64
//   bitmap       ceil(chunk_count / 8) bytes, bit i set = chunk i complete
// ---------------------------------------------------------------------------

const MANIFEST_MAGIC: &[u8; 8] = b"LGCHNK01";
const MANIFEST_VERSION: u32 = 1;
const MANIFEST_HEADER_LEN: usize = 8 + 4 + 8 + 8 + 8 + 8;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChunkManifest {
    file_size: u64,
    chunk_size: u64,
    dc_id: i32,
    completed: Vec<bool>,
}

impl ChunkManifest {
    fn new(file_size: u64, chunk_size: u64, dc_id: i32) -> Self {
        let count = chunk_count(file_size, chunk_size);
        let len = usize::try_from(count).unwrap_or(usize::MAX);
        Self {
            file_size,
            chunk_size,
            dc_id,
            completed: vec![false; len],
        }
    }

    fn chunk_count(&self) -> u64 {
        chunk_count(self.file_size, self.chunk_size)
    }

    fn matches(&self, file_size: u64, chunk_size: u64, dc_id: i32) -> bool {
        self.file_size == file_size && self.chunk_size == chunk_size && self.dc_id == dc_id
    }

    fn mark_complete(&mut self, index: u64) -> bool {
        let idx = match usize::try_from(index) {
            Ok(i) => i,
            Err(_) => return false,
        };
        match self.completed.get_mut(idx) {
            Some(slot) => {
                *slot = true;
                true
            }
            None => false,
        }
    }

    fn is_complete(&self, index: u64) -> bool {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.completed.get(i))
            .copied()
            .unwrap_or(false)
    }

    fn pending_indices(&self) -> Vec<u64> {
        (0..self.chunk_count())
            .filter(|&i| !self.is_complete(i))
            .collect()
    }

    fn is_all_complete(&self) -> bool {
        self.chunk_count() > 0 && self.pending_indices().is_empty()
    }

    /// Sum of the byte lengths of completed chunks. Resumed chunks are
    /// counted exactly once, so progress never double-counts them.
    fn completed_bytes(&self) -> u64 {
        let mut sum = 0u64;
        for (i, &done) in self.completed.iter().enumerate() {
            if done {
                sum = sum.saturating_add(expected_chunk_len(
                    i as u64,
                    self.file_size,
                    self.chunk_size,
                ));
            }
        }
        sum
    }

    fn to_bytes(&self) -> Vec<u8> {
        let bitmap_len = self.completed.len().div_ceil(8);
        let mut out = Vec::with_capacity(MANIFEST_HEADER_LEN + bitmap_len);
        out.extend_from_slice(MANIFEST_MAGIC);
        out.extend_from_slice(&MANIFEST_VERSION.to_le_bytes());
        out.extend_from_slice(&self.file_size.to_le_bytes());
        out.extend_from_slice(&self.chunk_size.to_le_bytes());
        out.extend_from_slice(&(i64::from(self.dc_id)).to_le_bytes());
        out.extend_from_slice(&self.chunk_count().to_le_bytes());
        let mut bitmap = vec![0u8; bitmap_len];
        for (i, &done) in self.completed.iter().enumerate() {
            if done {
                bitmap[i / 8] |= 1 << (i % 8);
            }
        }
        out.extend_from_slice(&bitmap);
        out
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < MANIFEST_HEADER_LEN {
            return None;
        }
        if &bytes[0..8] != MANIFEST_MAGIC {
            return None;
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
        if version != MANIFEST_VERSION {
            return None;
        }
        let file_size = u64::from_le_bytes(bytes[12..20].try_into().ok()?);
        let chunk_size = u64::from_le_bytes(bytes[20..28].try_into().ok()?);
        let dc_id = i64::from_le_bytes(bytes[28..36].try_into().ok()?);
        let count = u64::from_le_bytes(bytes[36..44].try_into().ok()?);
        if file_size > 0 && chunk_size == 0 {
            return None;
        }
        if count != chunk_count(file_size, chunk_size) {
            return None;
        }
        let bitmap_len = usize::try_from(count.div_ceil(8)).ok()?;
        if bytes.len() != MANIFEST_HEADER_LEN + bitmap_len {
            return None;
        }
        let count_usize = usize::try_from(count).ok()?;
        let mut completed = vec![false; count_usize];
        for i in 0..count_usize {
            completed[i] = bytes[MANIFEST_HEADER_LEN + i / 8] & (1 << (i % 8)) != 0;
        }
        Some(Self {
            file_size,
            chunk_size,
            dc_id: i32::try_from(dc_id).ok()?,
            completed,
        })
    }
}

/// `<output>.part`: bytes are seek-written here and renamed into place only
/// once the download is complete.
pub fn part_path_for(output_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.part", output_path.display()))
}

/// `<output>.chunks`: sidecar manifest for the `.part` file.
pub fn chunks_sidecar_path(output_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.chunks", output_path.display()))
}

fn load_manifest(
    sidecar_path: &Path,
    file_size: u64,
    chunk_size: u64,
    dc_id: i32,
) -> Option<ChunkManifest> {
    let bytes = std::fs::read(sidecar_path).ok()?;
    let manifest = ChunkManifest::from_bytes(&bytes)?;
    if manifest.matches(file_size, chunk_size, dc_id) {
        Some(manifest)
    } else {
        None
    }
}

fn next_manifest_temp_counter() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// Atomically persist `manifest`: write to a unique sibling temp file,
/// `sync_all`, then `rename` over the sidecar. The temp file is removed on
/// error so a failed persist never leaves a torn manifest behind.
fn persist_manifest_atomic(sidecar_path: &Path, manifest: &ChunkManifest) -> std::io::Result<()> {
    let temp_path = PathBuf::from(format!(
        "{}.tmp-{}-{}",
        sidecar_path.display(),
        std::process::id(),
        next_manifest_temp_counter()
    ));
    let write_result = (|| -> std::io::Result<()> {
        let mut temp = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temp_path)?;
        std::io::Write::write_all(&mut temp, &manifest.to_bytes())?;
        temp.sync_all()?;
        drop(temp);
        std::fs::rename(&temp_path, sidecar_path)
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    write_result
}

/// Move the finished `.part` file into place and only then remove the
/// `.chunks` sidecar. Callers must drop their file handle first (required
/// for the rename on Windows).
async fn finalize_part(
    part_path: &Path,
    output_path: &Path,
    sidecar_path: &Path,
) -> anyhow::Result<()> {
    match tokio::fs::rename(part_path, output_path).await {
        Ok(()) => {}
        Err(first_err) => {
            // Windows cannot rename over an existing destination.
            if tokio::fs::metadata(output_path).await.is_ok() {
                tokio::fs::remove_file(output_path).await?;
                tokio::fs::rename(part_path, output_path)
                    .await
                    .map_err(|_| first_err)?;
            } else {
                return Err(first_err.into());
            }
        }
    }
    let _ = tokio::fs::remove_file(sidecar_path).await;
    Ok(())
}

// `grammers-client` 0.8.1 exposes no CDN download/decrypt API: it always
// requests `cdn_supported: false` and would panic on a redirect. CDN file
// bytes are AES-256-CTR encrypted, and this crate has no direct `aes`/`ctr`
// dependency (adding crates is outside this change's allowlist), so a
// redirect is failed loudly instead of being silently truncated.
fn cdn_redirect_unsupported_error(dc_id: i32) -> anyhow::Error {
    anyhow::anyhow!(
        "cdn_redirect_unsupported_no_aes_ctr: Telegram returned upload.FileCdnRedirect \
         for DC {} but this build cannot decrypt CDN files (no aes/ctr dependency); \
         the partial download in the .part file is kept for a later retry",
        dc_id
    )
}

// ---------------------------------------------------------------------------
// Download paths
// ---------------------------------------------------------------------------

pub async fn download_file(
    client: &Client,
    media: &MediaLocation,
    output_path: &Path,
    progress_tx: mpsc::Sender<libreget_core::models::progress::ProgressUpdate>,
    cancel_token: &CancellationToken,
) -> anyhow::Result<u64> {
    tracing::info!(
        "[tg-dl] starting download: size={}, dc={}, path={}",
        media.size,
        media.dc_id,
        output_path.display()
    );

    let part_path = part_path_for(output_path);
    let sidecar_path = chunks_sidecar_path(output_path);
    let chunk_size = MAX_CHUNK_SIZE as u64;

    let use_parallel =
        media.size >= RESUME_THRESHOLD_BYTES && chunk_count(media.size, chunk_size) > 1;

    let downloaded = if use_parallel {
        download_parallel_resumable(
            client,
            media,
            output_path,
            &part_path,
            &sidecar_path,
            progress_tx.clone(),
            cancel_token,
        )
        .await?
    } else {
        download_sequential(
            client,
            media,
            output_path,
            &part_path,
            &sidecar_path,
            progress_tx.clone(),
            cancel_token,
        )
        .await?
    };

    tracing::info!(
        "[tg-dl] download complete: {} bytes, dc={}",
        downloaded,
        media.dc_id
    );
    Ok(downloaded)
}

/// Parallel, resumable download into `.part` + `.chunks`.
///
/// Every completed chunk is written at its exact offset, `sync_all`ed, and
/// only then recorded in the sidecar (atomically persisted). On error or
/// cancel both files are kept so a retry resumes from the manifest; they are
/// removed only after the final rename into place succeeds.
async fn download_parallel_resumable(
    client: &Client,
    media: &MediaLocation,
    output_path: &Path,
    part_path: &Path,
    sidecar_path: &Path,
    progress_tx: mpsc::Sender<libreget_core::models::progress::ProgressUpdate>,
    cancel_token: &CancellationToken,
) -> anyhow::Result<u64> {
    let total = media.size;
    let chunk_size = MAX_CHUNK_SIZE as u64;

    ensure_auth_on_dc(client, media.dc_id).await?;

    // Validate any existing sidecar against this download. A missing `.part`,
    // an unreadable/corrupt sidecar, or a file_size/chunk_size/dc_id mismatch
    // discards stale state and restarts cleanly from scratch.
    let part_exists = tokio::fs::metadata(part_path).await.is_ok();
    let mut manifest = if part_exists {
        load_manifest(sidecar_path, total, chunk_size, media.dc_id)
    } else {
        None
    };
    let resumed = manifest.is_some();
    if !resumed {
        let _ = tokio::fs::remove_file(sidecar_path).await;
        manifest = Some(ChunkManifest::new(total, chunk_size, media.dc_id));
    }
    let mut manifest =
        manifest.unwrap_or_else(|| ChunkManifest::new(total, chunk_size, media.dc_id));

    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(part_path)
        .await?;

    let part_len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    if !resumed || part_len != total {
        if resumed && part_len != total {
            tracing::warn!(
                "[tg-dl] .part length {} != expected {}; discarding resume state for {}",
                part_len,
                total,
                part_path.display()
            );
            manifest = ChunkManifest::new(total, chunk_size, media.dc_id);
        }
        // Pre-allocate so workers can seek-write at exact chunk offsets.
        file.set_len(total).await?;
        persist_manifest_atomic(sidecar_path, &manifest)?;
    }

    let already_downloaded = manifest.completed_bytes();
    let pending = manifest.pending_indices();
    if pending.is_empty() {
        file.sync_all().await?;
        drop(file);
        finalize_part(part_path, output_path, sidecar_path).await?;
        let _ = progress_tx
            .send(libreget_core::models::progress::ProgressUpdate::percent(
                100.0,
            ))
            .await;
        return Ok(total);
    }

    if already_downloaded > 0 {
        tracing::info!(
            "[tg-dl] resuming: {} of {} chunks ({} bytes) already on disk",
            manifest.chunk_count() - pending.len() as u64,
            manifest.chunk_count(),
            already_downloaded
        );
        if total > 0 {
            let percent = (already_downloaded as f64 / total as f64) * 100.0;
            let _ = progress_tx
                .send(libreget_core::models::progress::ProgressUpdate::percent(
                    percent.min(100.0),
                ))
                .await;
        }
    }

    let worker_count = PARALLEL_WORKERS.min(pending.len()).max(1);
    let queue = Arc::new(Mutex::new(VecDeque::from(pending)));
    let manifest = Arc::new(Mutex::new(manifest));
    let file = Arc::new(Mutex::new(file));
    let downloaded = Arc::new(AtomicU64::new(already_downloaded));
    let dc_shared = Arc::new(AtomicI32::new(media.dc_id));
    let stop = cancel_token.child_token();

    let mut join_set: JoinSet<anyhow::Result<()>> = JoinSet::new();
    for _ in 0..worker_count {
        let client = client.clone();
        let location = media.location.clone();
        let queue = queue.clone();
        let manifest = manifest.clone();
        let file = file.clone();
        let downloaded = downloaded.clone();
        let dc_shared = dc_shared.clone();
        let stop = stop.clone();
        let progress_tx = progress_tx.clone();
        let sidecar_path = sidecar_path.to_path_buf();

        join_set.spawn(async move {
            loop {
                if stop.is_cancelled() {
                    return Err(anyhow::anyhow!("Download cancelled"));
                }
                let index = {
                    let mut guard = queue.lock().await;
                    guard.pop_front()
                };
                let Some(index) = index else {
                    return Ok(());
                };

                let (start, end) = chunk_range(index, total, chunk_size);
                let expected_len = end.saturating_sub(start);
                let offset = i64::try_from(start).map_err(|_| {
                    anyhow::anyhow!("chunk offset {} overflows i64", start)
                })?;
                // Always request the full aligned chunk size: Telegram rejects
                // unaligned limits with 400 LIMIT_INVALID. For the final
                // chunk it returns only the remaining bytes, and the write
                // below clamps to `expected_len`.
                let limit = MAX_CHUNK_SIZE;

                let mut attempts: u32 = 0;
                loop {
                    attempts += 1;
                    if attempts > MAX_CHUNK_ATTEMPTS {
                        return Err(anyhow::anyhow!(
                            "upload.getFile failed at offset {} after {} attempts",
                            offset,
                            MAX_CHUNK_ATTEMPTS
                        ));
                    }
                    if stop.is_cancelled() {
                        return Err(anyhow::anyhow!("Download cancelled"));
                    }

                    let dc = dc_shared.load(Ordering::Relaxed);
                    let request = tl::functions::upload::GetFile {
                        precise: true,
                        cdn_supported: false,
                        location: location.clone(),
                        offset,
                        limit,
                    };

                    match client.invoke_in_dc(dc, &request).await {
                        Ok(tl::enums::upload::File::File(f)) => {
                            if (f.bytes.len() as u64) < expected_len {
                                tracing::warn!(
                                    "[tg-dl] short chunk at offset {}: {} of {} bytes, retrying",
                                    offset,
                                    f.bytes.len(),
                                    expected_len
                                );
                                continue;
                            }
                            // Clamp to the expected length: never write past
                            // this chunk's range or past `media.size`.
                            let slice = &f.bytes[..expected_len as usize];
                            {
                                let mut guard = file.lock().await;
                                guard.seek(std::io::SeekFrom::Start(start)).await?;
                                guard.write_all(slice).await?;
                                guard.sync_all().await?;
                            }
                            {
                                let mut guard = manifest.lock().await;
                                guard.mark_complete(index);
                                persist_manifest_atomic(&sidecar_path, &guard)?;
                            }
                            let new_total = downloaded.fetch_add(expected_len, Ordering::Relaxed)
                                + expected_len;
                            if total > 0 {
                                let percent = (new_total as f64 / total as f64) * 100.0;
                                let _ = progress_tx
                                    .send(
                                        libreget_core::models::progress::ProgressUpdate::percent(
                                            percent.min(100.0),
                                        ),
                                    )
                                    .await;
                            }
                            break;
                        }
                        Ok(tl::enums::upload::File::CdnRedirect(redirect)) => {
                            return Err(cdn_redirect_unsupported_error(redirect.dc_id));
                        }
                        Err(grammers_mtsender::InvocationError::Rpc(ref err))
                            if err.name == "AUTH_KEY_UNREGISTERED" =>
                        {
                            {
                                let mut copied = auth_copied_dcs().lock().await;
                                copied.retain(|&d| d != dc);
                            }
                            ensure_auth_on_dc(&client, dc).await?;
                        }
                        Err(grammers_mtsender::InvocationError::Rpc(ref err))
                            if err.code == FILE_MIGRATE_ERROR =>
                        {
                            let new_dc = err.value.map(|v| v as i32).unwrap_or(dc);
                            tracing::info!("[tg-dl] FILE_MIGRATE to DC {}", new_dc);
                            dc_shared.store(new_dc, Ordering::Relaxed);
                            ensure_auth_on_dc(&client, new_dc).await?;
                        }
                        Err(ref e) => {
                            let err_str = e.to_string();
                            if let Some(secs) = super::api::parse_flood_wait_secs(&err_str) {
                                tracing::warn!(
                                    "[tg-dl] FLOOD_WAIT {}s on upload.getFile chunk at offset {}",
                                    secs,
                                    offset
                                );
                                tokio::select! {
                                    _ = tokio::time::sleep(Duration::from_secs(secs.saturating_add(1))) => {},
                                    _ = stop.cancelled() => {
                                        return Err(anyhow::anyhow!("Download cancelled"));
                                    }
                                }
                                continue;
                            }
                            tracing::warn!(
                                "[tg-dl] upload.getFile chunk at offset {} failed (attempt {}): {}",
                                offset,
                                attempts,
                                err_str
                            );
                            tokio::select! {
                                _ = tokio::time::sleep(Duration::from_millis(200 * u64::from(attempts))) => {},
                                _ = stop.cancelled() => {
                                    return Err(anyhow::anyhow!("Download cancelled"));
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    let mut first_err: Option<anyhow::Error> = None;
    while let Some(result) = join_set.join_next().await {
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
                stop.cancel();
            }
            Err(join_err) => {
                if first_err.is_none() {
                    first_err = Some(anyhow::anyhow!("download worker failed: {}", join_err));
                }
                stop.cancel();
            }
        }
    }

    {
        let guard = file.lock().await;
        let _ = guard.sync_all().await;
    }
    // Close the handle before any rename (mandatory on Windows).
    drop(file);

    if let Some(err) = first_err {
        // Keep `.part` and `.chunks` so a retry resumes where this stopped.
        // The manifest was already persisted after every completed chunk;
        // persist once more (best effort) so no in-memory mark is lost.
        let snapshot = manifest.lock().await.clone();
        let _ = persist_manifest_atomic(sidecar_path, &snapshot);
        return Err(err);
    }

    if !manifest.lock().await.is_all_complete() {
        return Err(anyhow::anyhow!(
            "download incomplete: not all chunks completed for {}",
            output_path.display()
        ));
    }

    finalize_part(part_path, output_path, sidecar_path).await?;
    let _ = progress_tx
        .send(libreget_core::models::progress::ProgressUpdate::percent(
            100.0,
        ))
        .await;
    Ok(total)
}

/// Sequential streaming download for small files and unknown sizes. Bytes go
/// straight to `.part` as they arrive (never buffered whole in RAM); the
/// `.part` file is kept on error/cancel and renamed into place on success.
async fn download_sequential(
    client: &Client,
    media: &MediaLocation,
    output_path: &Path,
    part_path: &Path,
    sidecar_path: &Path,
    progress_tx: mpsc::Sender<libreget_core::models::progress::ProgressUpdate>,
    cancel_token: &CancellationToken,
) -> anyhow::Result<u64> {
    let mut dc = media.dc_id;
    ensure_auth_on_dc(client, dc).await?;

    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(part_path)
        .await?;
    let mut downloaded: u64 = 0;
    let mut offset: i64 = 0;
    let mut flood_retries: u32 = 0;

    loop {
        if cancel_token.is_cancelled() {
            drop(file);
            return Err(anyhow::anyhow!("Download cancelled"));
        }

        let request = tl::functions::upload::GetFile {
            precise: true,
            cdn_supported: false,
            location: media.location.clone(),
            offset,
            limit: MAX_CHUNK_SIZE,
        };

        match client.invoke_in_dc(dc, &request).await {
            Ok(tl::enums::upload::File::File(f)) => {
                if f.bytes.is_empty() {
                    break;
                }

                // Never write past the declared size (guards against a
                // server returning more bytes than the document claims).
                let chunk: &[u8] = if media.size > 0 {
                    let remaining = media.size.saturating_sub(downloaded);
                    if remaining == 0 {
                        break;
                    }
                    let n = (f.bytes.len() as u64).min(remaining) as usize;
                    &f.bytes[..n]
                } else {
                    &f.bytes
                };
                let received_full_chunk = f.bytes.len() >= MAX_CHUNK_SIZE as usize;
                file.write_all(chunk).await?;
                downloaded += chunk.len() as u64;
                offset += MAX_CHUNK_SIZE as i64;

                if media.size > 0 {
                    let percent = (downloaded as f64 / media.size as f64) * 100.0;
                    let _ = progress_tx
                        .send(libreget_core::models::progress::ProgressUpdate::percent(
                            percent.min(100.0),
                        ))
                        .await;
                }

                if !received_full_chunk {
                    break;
                }
                if media.size > 0 && downloaded >= media.size {
                    break;
                }
            }
            Ok(tl::enums::upload::File::CdnRedirect(redirect)) => {
                drop(file);
                return Err(cdn_redirect_unsupported_error(redirect.dc_id));
            }
            Err(grammers_mtsender::InvocationError::Rpc(ref err))
                if err.name == "AUTH_KEY_UNREGISTERED" =>
            {
                let home_dc = super::auth::get_home_dc();
                if dc == home_dc {
                    drop(file);
                    return Err(anyhow::anyhow!(
                        "Telegram session is unauthorized. Please log in again."
                    ));
                }
                tracing::warn!(
                    "[tg-dl] AUTH_KEY_UNREGISTERED on DC {}, re-copying auth",
                    dc
                );
                {
                    let mut copied = auth_copied_dcs().lock().await;
                    copied.retain(|&d| d != dc);
                }
                ensure_auth_on_dc(client, dc).await?;
                continue;
            }
            Err(grammers_mtsender::InvocationError::Rpc(ref err))
                if err.code == FILE_MIGRATE_ERROR =>
            {
                let new_dc = err.value.map(|v| v as i32).unwrap_or(dc);
                tracing::info!("[tg-dl] FILE_MIGRATE to DC {}", new_dc);
                dc = new_dc;
                ensure_auth_on_dc(client, dc).await?;
                continue;
            }
            Err(e) => {
                let err_str = e.to_string();
                if let Some(secs) = super::api::parse_flood_wait_secs(&err_str) {
                    if flood_retries < 3 {
                        flood_retries += 1;
                        tracing::warn!(
                            "[tg-dl] FLOOD_WAIT {}s on upload.getFile, waiting {}s (retry {}/3)",
                            secs,
                            secs.saturating_add(1),
                            flood_retries
                        );
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(secs.saturating_add(1))) => {},
                            _ = cancel_token.cancelled() => {
                                drop(file);
                                return Err(anyhow::anyhow!("Download cancelled"));
                            }
                        }
                        continue;
                    }
                }
                drop(file);
                return Err(anyhow::anyhow!("upload.getFile failed: {}", e));
            }
        }
    }

    file.sync_all().await?;
    drop(file);
    finalize_part(part_path, output_path, sidecar_path).await?;
    Ok(downloaded)
}

pub async fn fetch_media_chunk(
    client: &Client,
    media: &MediaLocation,
    aligned_offset: i64,
    limit: i32,
) -> anyhow::Result<Vec<u8>> {
    if aligned_offset < 0 {
        return Err(anyhow::anyhow!(
            "fetch_media_chunk: negative offset {}",
            aligned_offset
        ));
    }
    if limit <= 0 {
        return Err(anyhow::anyhow!(
            "fetch_media_chunk: non-positive limit {}",
            limit
        ));
    }
    let limit = limit.min(MAX_CHUNK_SIZE);
    let mut dc = media.dc_id;
    ensure_auth_on_dc(client, dc).await?;

    for _ in 0..5 {
        let request = tl::functions::upload::GetFile {
            precise: true,
            cdn_supported: false,
            location: media.location.clone(),
            offset: aligned_offset,
            limit,
        };

        match client.invoke_in_dc(dc, &request).await {
            Ok(tl::enums::upload::File::File(f)) => return Ok(f.bytes),
            Ok(tl::enums::upload::File::CdnRedirect(redirect)) => {
                return Err(cdn_redirect_unsupported_error(redirect.dc_id));
            }
            Err(grammers_mtsender::InvocationError::Rpc(ref err))
                if err.name == "AUTH_KEY_UNREGISTERED" =>
            {
                {
                    let mut copied = auth_copied_dcs().lock().await;
                    copied.retain(|&d| d != dc);
                }
                ensure_auth_on_dc(client, dc).await?;
            }
            Err(grammers_mtsender::InvocationError::Rpc(ref err))
                if err.code == FILE_MIGRATE_ERROR =>
            {
                let new_dc = err.value.map(|v| v as i32).unwrap_or(dc);
                dc = new_dc;
                ensure_auth_on_dc(client, dc).await?;
            }
            Err(ref e) if super::api::parse_flood_wait_secs(&e.to_string()).is_some() => {
                let secs = super::api::parse_flood_wait_secs(&e.to_string()).unwrap_or(0);
                tracing::warn!("[tg-dl] FLOOD_WAIT {}s on upload.getFile chunk", secs);
                tokio::time::sleep(Duration::from_secs(secs.saturating_add(1))).await;
            }
            Err(e) => return Err(anyhow::anyhow!("upload.getFile failed: {}", e)),
        }
    }

    Err(anyhow::anyhow!("upload.getFile failed after retries"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_test_dir(name: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "libreget-tg-chunks-{}-{}-{}",
            name,
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn chunk_math_handles_zero_exact_multiple_and_remainder() {
        // Empty file: no chunks, no bytes, no range.
        assert_eq!(chunk_count(0, 256), 0);
        assert_eq!(expected_chunk_len(0, 0, 256), 0);
        assert_eq!(chunk_range(0, 0, 256), (0, 0));

        // Exact multiple: the last chunk is full sized.
        assert_eq!(chunk_count(1024, 256), 4);
        assert_eq!(expected_chunk_len(3, 1024, 256), 256);
        assert_eq!(chunk_range(3, 1024, 256), (768, 1024));

        // Remainder: the last chunk is short, earlier chunks are full.
        assert_eq!(chunk_count(1000, 256), 4);
        assert_eq!(expected_chunk_len(0, 1000, 256), 256);
        assert_eq!(expected_chunk_len(3, 1000, 256), 232);
        assert_eq!(chunk_range(3, 1000, 256), (768, 1000));

        // Out-of-range and overflowing indices never exceed the file size.
        assert_eq!(expected_chunk_len(99, 1000, 256), 0);
        assert_eq!(chunk_range(u64::MAX, 1000, 256), (1000, 1000));
        let sum: u64 = (0..chunk_count(1000, 256))
            .map(|i| expected_chunk_len(i, 1000, 256))
            .sum();
        assert_eq!(sum, 1000);
    }

    #[test]
    fn chunks_sidecar_round_trips_through_bytes_and_disk() {
        let mut manifest = ChunkManifest::new(1000, 256, 2);
        assert!(manifest.mark_complete(0));
        assert!(manifest.mark_complete(3));
        assert!(!manifest.mark_complete(99));

        let decoded = ChunkManifest::from_bytes(&manifest.to_bytes()).unwrap();
        assert_eq!(decoded, manifest);
        assert!(decoded.matches(1000, 256, 2));

        let dir = unique_test_dir("round-trip");
        let sidecar = dir.join("file.chunks");
        persist_manifest_atomic(&sidecar, &manifest).unwrap();
        let loaded = load_manifest(&sidecar, 1000, 256, 2).unwrap();
        assert_eq!(loaded, manifest);
        assert!(loaded.is_complete(0));
        assert!(!loaded.is_complete(1));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chunks_sidecar_mismatch_or_corruption_invalidates_state() {
        let dir = unique_test_dir("mismatch");
        let sidecar = dir.join("file.chunks");

        let mut manifest = ChunkManifest::new(1000, 256, 2);
        manifest.mark_complete(0);
        persist_manifest_atomic(&sidecar, &manifest).unwrap();

        // Any of file_size / chunk_size / dc_id changing discards the state.
        assert!(load_manifest(&sidecar, 2000, 256, 2).is_none());
        assert!(load_manifest(&sidecar, 1000, 512, 2).is_none());
        assert!(load_manifest(&sidecar, 1000, 256, 5).is_none());
        assert!(load_manifest(&sidecar, 1000, 256, 2).is_some());

        // Corrupt and truncated sidecars are rejected too.
        std::fs::write(&sidecar, b"not a manifest").unwrap();
        assert!(load_manifest(&sidecar, 1000, 256, 2).is_none());
        let mut truncated = manifest.to_bytes();
        truncated.truncate(10);
        assert!(ChunkManifest::from_bytes(&truncated).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resume_skips_completed_chunks_without_double_counting() {
        let mut manifest = ChunkManifest::new(1000, 256, 2);
        manifest.mark_complete(0);
        manifest.mark_complete(3);

        assert_eq!(manifest.pending_indices(), vec![1, 2]);
        // Chunk 0 is 256 bytes and chunk 3 is the 232 byte tail.
        assert_eq!(manifest.completed_bytes(), 256 + 232);
        assert!(!manifest.is_all_complete());

        manifest.mark_complete(1);
        manifest.mark_complete(2);
        assert!(manifest.is_all_complete());
        assert_eq!(manifest.completed_bytes(), 1000);
        assert!(manifest.pending_indices().is_empty());
    }

    #[test]
    fn keep_on_error_preserves_part_and_manifest_for_resume() {
        // Simulates stopping mid-download: chunk 0 was written at its offset
        // and recorded in the manifest, then the download fails. Neither
        // file is removed, so a retry can resume from chunk 1.
        let dir = unique_test_dir("keep-on-error");
        let output = dir.join("file.bin");
        let part = part_path_for(&output);
        let sidecar = chunks_sidecar_path(&output);

        let mut part_file = std::fs::File::create(&part).unwrap();
        part_file.set_len(1000).unwrap();
        use std::io::{Seek, SeekFrom, Write};
        part_file.seek(SeekFrom::Start(0)).unwrap();
        part_file.write_all(&[7u8; 256]).unwrap();
        part_file.sync_all().unwrap();
        drop(part_file);

        let mut manifest = ChunkManifest::new(1000, 256, 2);
        manifest.mark_complete(0);
        persist_manifest_atomic(&sidecar, &manifest).unwrap();

        assert!(part.exists());
        assert!(sidecar.exists());
        let loaded = load_manifest(&sidecar, 1000, 256, 2).unwrap();
        assert_eq!(loaded.pending_indices(), vec![1, 2, 3]);
        assert_eq!(std::fs::metadata(&part).unwrap().len(), 1000);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn finalize_removes_sidecar_only_after_rename_succeeds() {
        let dir = unique_test_dir("finalize");
        let output = dir.join("file.bin");
        let part = part_path_for(&output);
        let sidecar = chunks_sidecar_path(&output);

        std::fs::write(&part, b"finished-bytes").unwrap();
        let manifest = ChunkManifest::new(14, 256, 2);
        persist_manifest_atomic(&sidecar, &manifest).unwrap();

        finalize_part(&part, &output, &sidecar).await.unwrap();

        assert_eq!(std::fs::read(&output).unwrap(), b"finished-bytes");
        assert!(!part.exists());
        assert!(!sidecar.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_paths_append_suffixes_to_the_output_path() {
        let output = Path::new("/tmp/example/photo.jpg");
        assert_eq!(
            part_path_for(output),
            PathBuf::from("/tmp/example/photo.jpg.part")
        );
        assert_eq!(
            chunks_sidecar_path(output),
            PathBuf::from("/tmp/example/photo.jpg.chunks")
        );
    }
}
