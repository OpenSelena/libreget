use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::anyhow;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, ItemKey};
use lofty::tag::{ItemValue, Tag, TagItem};
use tokio_util::sync::CancellationToken;

use super::api::RjAudioMeta;

struct TempFileGuard {
    path: Option<PathBuf>,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub(crate) fn sniff_image_mime(bytes: &[u8]) -> Option<MimeType> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(MimeType::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MimeType::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(MimeType::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(MimeType::Bmp)
    } else {
        None
    }
}

/// Replaces malformed non-alphabetic language codes (such as legacy ID3v2.3
/// `\0\0\0` COMM/USLT frames) with `UNKNOWN_LANGUAGE` so `lofty` 0.25 can
/// re-save the tag without rejecting it.
fn sanitize_invalid_lang_items(tag: &mut Tag) {
    let bad_lang_items: Vec<TagItem> = tag
        .items()
        .filter(|i| !i.lang().iter().all(|b| b.is_ascii_alphabetic()))
        .cloned()
        .collect();
    if bad_lang_items.is_empty() {
        return;
    }

    for key in bad_lang_items
        .iter()
        .map(|i| i.key())
        .collect::<HashSet<_>>()
    {
        let _ = tag
            .take_filter(key, |i| !i.lang().iter().all(|b| b.is_ascii_alphabetic()))
            .count();
    }
    for mut item in bad_lang_items {
        item.set_lang(lofty::tag::items::UNKNOWN_LANGUAGE);
        let _ = tag.push(item);
    }
}

fn non_empty_trimmed(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn temp_sibling_path(path: &Path) -> PathBuf {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("tmp");
    let token = uuid::Uuid::new_v4().simple().to_string();
    let normal = format!(".rj_{}.{ext}", &token[..8]);
    let parent_units = parent.to_string_lossy().encode_utf16().count();
    let normal_units = normal.encode_utf16().count();
    if parent_units.saturating_add(1).saturating_add(normal_units) <= super::MAX_WINDOWS_PATH_CHARS
    {
        parent.join(normal)
    } else {
        parent.join(format!(".t{}.{ext}", &token[..6]))
    }
}

/// Writes Radio Javan metadata and/or optional cover art to a sibling temp file,
/// then atomically renames it over `path` so cancellation or write errors
/// never corrupt or partially mutate the finished audio file.
pub(crate) fn write_tags_atomic_opts(
    path: &Path,
    meta: Option<&RjAudioMeta>,
    cover: Option<(Arc<[u8]>, MimeType)>,
    cancel: Option<&CancellationToken>,
) -> anyhow::Result<()> {
    if meta.is_none() && cover.is_none() {
        return Ok(());
    }
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        anyhow::bail!("Tagging cancelled");
    }

    let tmp_path = temp_sibling_path(path);
    let mut guard = TempFileGuard::new(tmp_path.clone());
    std::fs::copy(path, &tmp_path)?;

    let mut tagged = lofty::read_from_path(&tmp_path).map_err(|e| anyhow!(e.to_string()))?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| anyhow!("Audio format does not support {tag_type:?} tags"))?;

    sanitize_invalid_lang_items(tag);

    if let Some(meta) = meta {
        if let Some(title) = non_empty_trimmed(Some(meta.title.as_str())) {
            tag.set_title(title.to_string());
        }
        if let Some(artist) = non_empty_trimmed(Some(meta.artist.as_str())) {
            tag.set_artist(artist.to_string());
        }
        if let Some(album) = non_empty_trimmed(meta.album.as_deref()) {
            tag.set_album(album.to_string());
        }
        if let Some(album_artist) = non_empty_trimmed(meta.album_artist.as_deref()) {
            let _ = tag.insert_text(ItemKey::AlbumArtist, album_artist.to_string());
        }
        if let Some(tn) = meta.track_number {
            tag.set_track(tn);
        }
        if let Some(total) = meta.track_total {
            tag.set_track_total(total);
        }
        if let Some(year) = meta.year {
            // RecordingDate maps to TDRC (ID3v2), ©day (MP4/M4A), and DATE (Vorbis/FLAC).
            let _ = tag.insert_text(ItemKey::RecordingDate, year.to_string());
        }
        if let Some(comment) = non_empty_trimmed(meta.comment.as_deref()) {
            tag.set_comment(comment.to_string());
        }
        if let Some(lyrics) = non_empty_trimmed(meta.lyrics.as_deref()) {
            // Use UnsyncLyrics so ID3v2 (MP3) emits a standard USLT frame as well as MP4/Vorbis support.
            let _ = tag.insert_text(ItemKey::UnsyncLyrics, lyrics.to_string());
        }
        if let Some(source) = non_empty_trimmed(meta.source_url.as_deref()) {
            // lofty 0.25's ID3v2 conversion requires Text items for W* URL frames (WOAF),
            // then reads WOAF back as ItemValue::Locator (via tag.get_locators).
            if !tag.insert_text(ItemKey::AudioFileUrl, source.to_string()) {
                let _ = tag.insert(TagItem::new(
                    ItemKey::AudioFileUrl,
                    ItemValue::Locator(source.to_string()),
                ));
            }
        }
    }
    if let Some((data, mime)) = cover {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(
            Picture::unchecked(data.to_vec())
                .pic_type(PictureType::CoverFront)
                .mime_type(mime)
                .build(),
        );
    }

    if cancel.is_some_and(CancellationToken::is_cancelled) {
        anyhow::bail!("Tagging cancelled");
    }

    tagged
        .save_to_path(&tmp_path, WriteOptions::default())
        .map_err(|e| anyhow!(e.to_string()))?;

    if cancel.is_some_and(CancellationToken::is_cancelled) {
        anyhow::bail!("Tagging cancelled");
    }

    let mut last_err = None;
    for attempt in 0..3 {
        if cancel.is_some_and(CancellationToken::is_cancelled) {
            anyhow::bail!("Tagging cancelled");
        }
        match std::fs::rename(&tmp_path, path) {
            Ok(()) => {
                guard.disarm();
                return Ok(());
            }
            Err(e) if attempt < 2 => {
                tracing::warn!(
                    "[radiojavan] rename failed while tagging '{}' (attempt {}): {}, retrying...",
                    path.display(),
                    attempt + 1,
                    e
                );
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(150 * (attempt as u64 + 1)));
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    Err(anyhow!(
        "Failed to replace tagged audio file '{}': {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[cfg(test)]
pub(crate) fn write_tags_atomic(
    path: &Path,
    meta: &RjAudioMeta,
    cover: Option<(Arc<[u8]>, MimeType)>,
    cancel: Option<&CancellationToken>,
) -> anyhow::Result<()> {
    write_tags_atomic_opts(path, Some(meta), cover, cancel)
}
