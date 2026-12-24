use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, PictureType};
use lofty::prelude::{Accessor, ItemKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use super::api::{
    extract_audio_ext_and_bitrate, parse_album_collection, parse_artist_collection,
    parse_playlist_collection, parse_podcast_item, parse_podcast_show_collection, parse_song_item,
    parse_u32_field, parse_video_item, proxy_key_from, push_unique_stream, read_body_capped,
    CoverCache, RjAudioMeta, RjItemKind, RjMediaStream, MAX_API_BYTES, MAX_COVER_BYTES,
};
use super::tagging::{sniff_image_mime, write_tags_atomic};
use super::url::{is_hls_url, parse_target, parse_url_summary, ArtistTab, RjContentKind, RjTarget};
use super::*;

fn sample_opts(
    quality: Option<&str>,
    format_id: Option<&str>,
    audio_format: Option<&str>,
) -> DownloadOptions {
    DownloadOptions {
        quality: quality.map(str::to_string),
        output_dir: PathBuf::from("."),
        filename_template: None,
        download_subtitles: false,
        include_auto_subtitles: false,
        download_mode: None,
        audio_format: audio_format.map(str::to_string),
        format_id: format_id.map(str::to_string),
        referer: None,
        extra_headers: None,
        page_url: None,
        user_agent: None,
        cancel_token: CancellationToken::new(),
        concurrent_fragments: 4,
        ytdlp_path: None,
        torrent_listen_port: None,
        torrent_id_slot: None,
        custom_ytdlp_args: None,
        torrent_files: None,
        torrent_auto_trackers: false,
        torrent_upnp: false,
    }
}

#[derive(Clone)]
struct MockResponse {
    status: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl MockResponse {
    fn json(body: &str) -> Self {
        Self {
            status: "200 OK",
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.as_bytes().to_vec(),
        }
    }

    fn text(status: &'static str, content_type: &str, body: &str) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body: body.as_bytes().to_vec(),
        }
    }

    fn bytes(status: &'static str, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body,
        }
    }

    fn with_header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.to_string(), v.to_string()));
        self
    }
}

async fn spawn_mock_server(
    handler: impl Fn(&str) -> MockResponse + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let seen_paths = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen_paths);
    let handler = Arc::new(handler);

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let seen = Arc::clone(&seen_clone);
            let handler = Arc::clone(&handler);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                seen.lock().unwrap().push(path.clone());
                let resp = handler(&path);
                let mut head = format!(
                    "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                    resp.status,
                    resp.body.len()
                );
                for (k, v) in &resp.headers {
                    head.push_str(&format!("{k}: {v}\r\n"));
                }
                head.push_str("\r\n");
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&resp.body).await;
            });
        }
    });

    (base, seen_paths, handle)
}

async fn spawn_raw_stream_server(
    header_override: &'static str,
    chunk: Vec<u8>,
    repeat: usize,
) -> (String, tokio::task::JoinHandle<()>) {
    let (base, _hits, handle) =
        spawn_raw_stream_server_counting(header_override, chunk, repeat).await;
    (base, handle)
}

async fn spawn_raw_stream_server_counting(
    header_override: &'static str,
    chunk: Vec<u8>,
    repeat: usize,
) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = Arc::clone(&hits);

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let chunk = chunk.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                let _ = socket.read(&mut buf).await;
                let _ = socket.write_all(header_override.as_bytes()).await;
                for _ in 0..repeat {
                    if socket.write_all(&chunk).await.is_err() {
                        break;
                    }
                }
                let _ = socket.shutdown().await;
            });
        }
    });

    (base, hits, handle)
}

fn synthetic_flac() -> Vec<u8> {
    let mut flac = Vec::new();
    flac.extend_from_slice(b"fLaC");
    flac.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    let mut streaminfo = [0u8; 34];
    streaminfo[0..2].copy_from_slice(&4096u16.to_be_bytes());
    streaminfo[2..4].copy_from_slice(&4096u16.to_be_bytes());
    streaminfo[10] = 0x0A;
    streaminfo[11] = 0xC4;
    streaminfo[12] = 0x42;
    streaminfo[13] = 0xF0;
    flac.extend_from_slice(&streaminfo);
    flac
}

fn synthetic_id3v23_mp3_with_null_comm_lang() -> Vec<u8> {
    let mut comm_payload = Vec::new();
    comm_payload.push(0x00);
    comm_payload.extend_from_slice(&[0x00, 0x00, 0x00]);
    comm_payload.push(0x00);
    comm_payload.extend_from_slice(b"legacy radiojavan comment");

    let mut frame = Vec::new();
    frame.extend_from_slice(b"COMM");
    frame.extend_from_slice(&(comm_payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&[0x00, 0x00]);
    frame.extend_from_slice(&comm_payload);

    let tag_size = frame.len() as u32;
    let synchsafe = [
        ((tag_size >> 21) & 0x7F) as u8,
        ((tag_size >> 14) & 0x7F) as u8,
        ((tag_size >> 7) & 0x7F) as u8,
        (tag_size & 0x7F) as u8,
    ];

    let mut mp3 = Vec::new();
    mp3.extend_from_slice(b"ID3");
    mp3.extend_from_slice(&[0x03, 0x00, 0x00]);
    mp3.extend_from_slice(&synchsafe);
    mp3.extend_from_slice(&frame);
    for _ in 0..2 {
        mp3.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        mp3.resize(mp3.len() + 413, 0x00);
    }
    mp3
}

fn fake_jpeg() -> Vec<u8> {
    vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xD9,
    ]
}

#[test]
fn host_matching_and_url_summary_accept_official_and_reject_spoofs() {
    assert!(RadioJavanDownloader::is_radiojavan_url(
        "https://play.radiojavan.com/podcast/yalda-mix-2026-deejay-al"
    ));
    assert!(RadioJavanDownloader::is_radiojavan_url(
        "https://www.radiojavan.com/mp3s/mp3/Ahllam-Jorm"
    ));
    assert!(RadioJavanDownloader::is_radiojavan_url(
        "https://rj.app/m/zE1gnaal"
    ));
    assert!(!RadioJavanDownloader::is_radiojavan_url(
        "https://evilradiojavan.com/song/foo"
    ));
    assert!(!RadioJavanDownloader::is_radiojavan_url(
        "https://radiojavan.com.evil.com/song/foo"
    ));
    assert!(!RadioJavanDownloader::is_radiojavan_url(
        "https://notrj.app/m/abc"
    ));
    assert!(!RadioJavanDownloader::is_radiojavan_url(
        "ftp://play.radiojavan.com/song/foo"
    ));

    let artist = parse_url_summary("https://play.radiojavan.com/artist/sami+beigi").unwrap();
    assert_eq!(artist.content_id, "sami beigi");
    assert_eq!(artist.content_type, RjContentKind::Playlist);

    let short_artist = parse_url_summary("https://rj.app/a/wMyqLvAx").unwrap();
    assert_eq!(short_artist.content_id, "wMyqLvAx");
    assert_eq!(short_artist.content_type, RjContentKind::Playlist);

    let show =
        parse_url_summary("https://play.radiojavan.com/podcast/show/4-Shanbe-Soori-Mix").unwrap();
    assert_eq!(show.content_id, "4-Shanbe-Soori-Mix");
    assert_eq!(show.content_type, RjContentKind::Playlist);
}

#[test]
fn parse_target_decodes_segments_and_rejects_blank_decoded_inputs() {
    assert_eq!(
        parse_target("https://play.radiojavan.com/song/my%20song"),
        Some(RjTarget::Song("my song".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/album/Sami%20Beigi%20Padeshah"),
        Some(RjTarget::Album("Sami Beigi Padeshah".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/artist/sami%20beigi/videos"),
        Some(RjTarget::Artist {
            name: "sami beigi".into(),
            tab: ArtistTab::Videos,
        })
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/podcast/show/4-Shanbe-Soori-Mix"),
        Some(RjTarget::PodcastShow("4-Shanbe-Soori-Mix".into()))
    );
    assert_eq!(
        parse_target("https://www.radiojavan.com/podcasts/podcast/show/4-Shanbe-Soori-Mix"),
        Some(RjTarget::PodcastShow("4-Shanbe-Soori-Mix".into()))
    );
    assert_eq!(
        parse_target("https://rj.app/ps/WLR4Qg0z"),
        Some(RjTarget::ShortPodcastShow("WLR4Qg0z".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/playlist/mp3/301b2173e6e9"),
        Some(RjTarget::Mp3Playlist("301b2173e6e9".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/playlist/abc123"),
        Some(RjTarget::AutoPlaylist("abc123".into()))
    );
    for invalid in [
        "https://play.radiojavan.com/",
        "https://play.radiojavan.com/song/",
        "https://play.radiojavan.com/song/%20",
        "https://play.radiojavan.com/artist/%20",
        "https://play.radiojavan.com/artist/++",
        "https://play.radiojavan.com/podcast/show/%20",
        "https://play.radiojavan.com/playlist/podcast/abc123",
        "https://rj.app/ps/%20",
    ] {
        assert_eq!(parse_target(invalid), None, "expected None for {invalid}");
        assert_eq!(parse_url_summary(invalid), None);
    }
}

#[test]
fn hls_detection_checks_path_only_case_insensitively() {
    assert!(is_hls_url(
        "https://host.media-rj.com/media/video/playlist.m3u8?token=abc"
    ));
    assert!(is_hls_url(
        "https://host.media-rj.com/media/video/PLAYLIST.M3U8#frag"
    ));
    assert!(!is_hls_url(
        "https://host.media-rj.com/media/video/file.mp4?fallback=playlist.m3u8"
    ));
    assert!(!is_hls_url(
        "https://host.media-rj.com/media/playlist.m3u8/segment0.ts"
    ));
}

#[test]
fn bitrate_detection_prefers_segment_markers_over_filename_tokens() {
    assert_eq!(
        extract_audio_ext_and_bitrate(
            "https://host.media-rj.com/media/mp3/mp3-128/320k-remix.mp3",
            "mp3"
        ),
        ("mp3-128".into(), "mp3".into(), Some(128.0))
    );
    assert_eq!(
        extract_audio_ext_and_bitrate(
            "https://host.media-rj.com/media/mp3/mp3-320/128k-edit.mp3",
            "mp3"
        ),
        ("mp3-320".into(), "mp3".into(), Some(320.0))
    );
    assert_eq!(
        extract_audio_ext_and_bitrate(
            "https://host.media-rj.com/media/mp3/1280kbps/track.mp3",
            "mp3"
        ),
        ("mp3".into(), "mp3".into(), None)
    );
    assert_eq!(
        extract_audio_ext_and_bitrate(
            "https://host.media-rj.com/media/mp3/aac-256/161228.m4a#t=10",
            "m4a"
        ),
        ("aac-256".into(), "m4a".into(), Some(256.0))
    );
    assert_eq!(
        extract_audio_ext_and_bitrate(
            "https://host.media-rj.com/media/podcast/mp3-192/5597.mp3",
            "mp3"
        ),
        ("mp3-192".into(), "mp3".into(), Some(192.0))
    );
}

#[test]
fn select_stream_matrix_for_audio_and_video() {
    // Podcast: aac-256 beats mp3-192 in auto mode.
    let pod_json = serde_json::json!({
        "id": 5597,
        "title": "Yalda Mix 2026",
        "podcast_artist": "Deejay Al",
        "link": "https://host2.media-rj.com/media/podcast/mp3-192/5597.mp3",
        "hq_link": "https://host2.media-rj.com/media/podcast/aac-256/5597.m4a",
        "lq_link": "https://host2.media-rj.com/media/podcast/aac-128/5597.m4a",
        "permlink": "Yalda-Mix-2026-DeeJay-AL"
    });
    let pod = parse_podcast_item(&pod_json).unwrap();
    assert_eq!(
        select_stream(&pod.streams, &sample_opts(None, None, None))
            .unwrap()
            .format_id,
        "aac-256"
    );
    assert_eq!(
        select_stream(&pod.streams, &sample_opts(Some("best"), None, None))
            .unwrap()
            .format_id,
        "aac-256"
    );
    assert_eq!(
        select_stream(&pod.streams, &sample_opts(None, None, Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-192"
    );

    // Song tied at 256kbps: AAC wins ties in auto mode; explicit mp3 honors mp3.
    let song_json = serde_json::json!({
        "id": 161228,
        "artist": "Ahllam",
        "song": "Jorm",
        "link": "https://host2.media-rj.com/media/mp3/mp3-256/161228.mp3",
        "hq_link": "https://host2.media-rj.com/media/mp3/aac-256/161228.m4a",
        "lq_link": "https://host2.media-rj.com/media/mp3/aac-128/161228.m4a",
        "permlink": "Ahllam-Jorm"
    });
    let song = parse_song_item(&song_json, None, None).unwrap();
    assert_eq!(
        select_stream(&song.streams, &sample_opts(None, None, None))
            .unwrap()
            .format_id,
        "aac-256"
    );
    assert_eq!(
        select_stream(&song.streams, &sample_opts(None, None, Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-256"
    );
    assert_eq!(
        select_stream(&song.streams, &sample_opts(Some("low"), None, None))
            .unwrap()
            .format_id,
        "aac-128"
    );

    // Multiple MP3 bitrates: explicit audio_format="mp3" picks max bitrate (320 over 128).
    let mut multi_mp3 = Vec::new();
    push_unique_stream(
        &mut multi_mp3,
        RjMediaStream {
            format_id: "mp3-128".into(),
            label: "MP3 128".into(),
            ext: "mp3".into(),
            url: "https://host.media-rj.com/mp3-128/1.mp3".into(),
            width: 0,
            height: 0,
            tbr_kbps: Some(128.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        },
    );
    push_unique_stream(
        &mut multi_mp3,
        RjMediaStream {
            format_id: "mp3-320".into(),
            label: "MP3 320".into(),
            ext: "mp3".into(),
            url: "https://host.media-rj.com/mp3-320/1.mp3".into(),
            width: 0,
            height: 0,
            tbr_kbps: Some(320.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        },
    );
    push_unique_stream(
        &mut multi_mp3,
        RjMediaStream {
            format_id: "aac-256".into(),
            label: "AAC 256".into(),
            ext: "m4a".into(),
            url: "https://host.media-rj.com/aac-256/1.m4a".into(),
            width: 0,
            height: 0,
            tbr_kbps: Some(256.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        },
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(None, None, None))
            .unwrap()
            .format_id,
        "mp3-320"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(None, None, Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-320"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(None, Some("mp3-128"), Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-128"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(Some("mp3-128"), None, None))
            .unwrap()
            .format_id,
        "mp3-128"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(Some("low"), None, Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-128"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(Some("128"), None, Some("mp3")))
            .unwrap()
            .format_id,
        "mp3-128"
    );
    assert_eq!(
        select_stream(&multi_mp3, &sample_opts(Some("1280"), None, None))
            .unwrap()
            .format_id,
        "mp3-320"
    );

    // Direct stream with unknown bitrate still beats HLS fallback with unknown bitrate.
    let direct_vs_hls = vec![
        RjMediaStream {
            format_id: "hls".into(),
            label: "HLS".into(),
            ext: "m4a".into(),
            url: "https://host.media-rj.com/a/playlist.m3u8".into(),
            width: 0,
            height: 0,
            tbr_kbps: None,
            has_video: false,
            has_audio: true,
            is_hls: true,
        },
        RjMediaStream {
            format_id: "mp3".into(),
            label: "MP3".into(),
            ext: "mp3".into(),
            url: "https://host.media-rj.com/a/file.mp3".into(),
            width: 0,
            height: 0,
            tbr_kbps: None,
            has_video: false,
            has_audio: true,
            is_hls: false,
        },
    ];
    assert_eq!(
        select_stream(&direct_vs_hls, &sample_opts(None, None, None))
            .unwrap()
            .format_id,
        "mp3"
    );

    // Video: lq (360p) precedes sd (268p) — 360p and 480p must pick 360p LQ, NOT 268p SD.
    let vid_json = serde_json::json!({
        "id": 9001,
        "artist": "Test",
        "song": "Tiers",
        "hd_4k_link": "https://host.media-rj.com/media/music_video/4k/test.mp4",
        "hq_link": "https://host.media-rj.com/media/music_video/hd/test.mp4",
        "lq_link": "https://host.media-rj.com/media/music_video/lq/test.mp4",
        "link": "https://host.media-rj.com/media/music_video/iphone_high/test.m4v",
        "permlink": "test-tiers"
    });
    let vid = parse_video_item(&vid_json).unwrap();
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("360p"), None, None))
            .unwrap()
            .format_id,
        "lq"
    );
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("480p"), None, None))
            .unwrap()
            .format_id,
        "lq"
    );
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("240p"), None, None))
            .unwrap()
            .format_id,
        "sd"
    );
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("1080p"), None, None))
            .unwrap()
            .format_id,
        "hd"
    );
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("sd"), None, None))
            .unwrap()
            .format_id,
        "sd"
    );
    assert_eq!(
        select_stream(&vid.streams, &sample_opts(Some("best"), None, None))
            .unwrap()
            .format_id,
        "4k"
    );
}

#[test]
fn parse_u32_field_handles_strings_and_rejects_overflow() {
    assert_eq!(parse_u32_field(Some(&serde_json::json!(7))), Some(7));
    assert_eq!(parse_u32_field(Some(&serde_json::json!("12"))), Some(12));
    assert_eq!(
        parse_u32_field(Some(&serde_json::json!(u64::MAX))),
        None,
        "must not truncate u64 values > u32::MAX"
    );
    assert_eq!(parse_u32_field(Some(&serde_json::json!("abc"))), None);

    let album_json = serde_json::json!({
        "id": 100,
        "artist": "A",
        "song": "Alb",
        "album": "Alb",
        "album_tracks": [
            {
                "id": 100,
                "artist": "A",
                "song": "S1",
                "link": "https://host.media-rj.com/media/mp3/mp3-256/100.mp3",
                "album": { "album": "Alb", "track": "3" }
            }
        ]
    });
    let alb = parse_album_collection(&album_json, "alb").unwrap();
    assert_eq!(alb.items[0].track_number, Some(3));

    // Playlist entries must not leak album track #, while podcast shows keep episode metadata.
    let pl_json = serde_json::json!([
        {
            "id": 157767,
            "artist": "Novan",
            "song": "Shodi Nooram",
            "type": "mp3",
            "permlink": "Novan-Shodi-Nooram",
            "link": "https://host2.media-rj.com/media/mp3/mp3-256/157767.mp3",
            "album": { "id": 99, "album": "Some Album", "artist": "Novan", "track": 5 }
        }
    ]);
    let pl = parse_playlist_collection(&pl_json, "301b2173e6e9", RjItemKind::Song).unwrap();
    assert!(!pl.is_album);
    let pl_entries = collection_entries(&pl);
    assert_eq!(pl_entries[0].index, 1);
    assert_eq!(pl_entries[0].title, "Novan - Shodi Nooram");

    let show_json = serde_json::json!({
        "type": "show",
        "title": "4-Shanbe Soori Mix",
        "podcasts": [
            {
                "id": 5271,
                "title": "4-Shanbe Soori Mix 1405",
                "podcast_artist": "DJ PS",
                "permlink": "4-Shanbe-Soori-Mix-1405-DJ-PS",
                "link": "https://host2.rjmedia-content.app/media/podcast/mp3-192/5271.mp3"
            }
        ]
    });
    let show = parse_podcast_show_collection(&show_json, "4-Shanbe-Soori-Mix").unwrap();
    assert_eq!(show.items.len(), 1);
    assert!(show.items[0].needs_full_meta);
}

#[test]
fn artist_all_and_songs_exclude_album_stubs_while_albums_tab_expands_urls() {
    let artist_json = serde_json::json!({
        "artist": "Sami Beigi",
        "mp3s": [
            { "id": 10, "artist": "Sami Beigi", "song": "Single", "permlink": "Sami-Single", "link": "https://host.media-rj.com/media/mp3/mp3-256/10.mp3" }
        ],
        "albums": [
            {
                "id": 99,
                "artist": "Sami Beigi",
                "song": "LeadOnlyStub",
                "permlink": "Sami-Lead-Stub",
                "link": "https://host.media-rj.com/media/mp3/mp3-256/99.mp3",
                "album": { "id": 2016, "album": "Padeshah", "artist": "Sami Beigi", "permlink": "Sami-Beigi-Padeshah" }
            }
        ],
        "videos": [
            { "id": 20, "artist": "Sami Beigi", "song": "Vid", "permlink": "sami-vid", "link": "https://host.media-rj.com/media/music_video/hq/vid.mp4" }
        ],
        "podcasts": []
    });
    let all = parse_artist_collection(&artist_json, "sami beigi", ArtistTab::All).unwrap();
    assert_eq!(all.items.len(), 2);
    assert!(all.items.iter().all(|i| i.id != "99"));

    let songs = parse_artist_collection(&artist_json, "sami beigi", ArtistTab::Songs).unwrap();
    assert_eq!(songs.items.len(), 1);
    assert_eq!(songs.items[0].id, "10");

    let albums = parse_artist_collection(&artist_json, "sami beigi", ArtistTab::Albums).unwrap();
    assert_eq!(albums.album_urls.len(), 1);
    assert_eq!(
        albums.album_urls[0].url,
        "https://play.radiojavan.com/album/Sami-Beigi-Padeshah"
    );
}

#[test]
fn sanitize_stem_guards_reserved_names_after_truncation_and_max_path() {
    assert_eq!(
        sanitize_stem("Ahllam - \"Jorm\" / test?."),
        "Ahllam - Jorm  test"
    );
    assert_eq!(sanitize_stem("احلام - جرم"), "احلام - جرم");
    assert_eq!(sanitize_stem("..."), "radiojavan_media");
    assert_eq!(sanitize_stem(&format!("CON{}x", " ".repeat(120))), "_CON");
    assert_eq!(sanitize_stem_with_limit("CON . foo", 5), "_CON");
    assert_eq!(sanitize_stem_with_limit("My Album . Track", 10), "My Album");
    assert_eq!(sanitize_stem_with_limit("COM1   x", 6), "_COM1");
    assert_eq!(sanitize_stem_with_limit("COM1.somethinglong", 6), "radioj");
    assert_eq!(sanitize_stem("nul.mp3"), "radiojavan_media");
    assert_eq!(sanitize_stem("COM1"), "radiojavan_media");
    assert!(!is_windows_reserved_name(&sanitize_stem("nul.mp3")));
    assert!(!is_windows_reserved_name(&sanitize_stem("COM1")));
    assert_eq!(
        sanitize_stem(&"a".repeat(200)).chars().count(),
        MAX_FILENAME_STEM_CHARS
    );

    let mut used_dirs = HashSet::new();
    assert_eq!(unique_dirname("Album", 20, &mut used_dirs), "Album");
    assert_eq!(unique_dirname("Album", 20, &mut used_dirs), "Album (2)");
    assert_eq!(unique_dirname("album", 20, &mut used_dirs), "album (3)");

    let mut used_files = HashSet::new();
    let f1 = unique_filename(&"x".repeat(20), "mp3", 12, &mut used_files);
    let f2 = unique_filename(&"x".repeat(20), "mp3", 12, &mut used_files);
    assert!(f1.chars().count() <= 12 + 4);
    assert!(f2.chars().count() <= 12 + 4);
    assert_ne!(f1, f2);

    let deep_parent = PathBuf::from(format!("C:\\{}", "a".repeat(220)));
    let budget = stem_budget_for_path(&deep_parent, "mp3", 6);
    assert!(budget < 40);
    assert!(
        deep_parent.to_string_lossy().chars().count() + 1 + budget + 4 + 6
            <= MAX_WINDOWS_PATH_CHARS
    );

    // Emoji surrogate pairs count as 2 UTF-16 code units each on Windows MAX_PATH.
    let emoji_parent = PathBuf::from(format!("C:\\{}", "🎵".repeat(110)));
    let emoji_budget = stem_budget_for_path(&emoji_parent, "mp3", 6);
    let emoji_stem = sanitize_stem_with_limit(&"🎶".repeat(30), emoji_budget);
    assert!(
        utf16_len(&emoji_parent.to_string_lossy()) + 1 + utf16_len(&emoji_stem) + 4 + 6
            <= MAX_WINDOWS_PATH_CHARS
    );

    // POSIX NAME_MAX counts UTF-8 bytes: 85 CJK chars = 255 bytes / 85 UTF-16 units.
    let cjk = "中".repeat(85);
    let cjk_bytes = utf8_stem_budget("mp3", 6);
    let cjk_stem = sanitize_stem_with_limits(&cjk, MAX_FILENAME_STEM_CHARS, cjk_bytes);
    let cjk_name = format!("{cjk_stem}.mp3.part");
    assert!(
        cjk_name.len() <= MAX_FILENAME_BYTES,
        "len={}",
        cjk_name.len()
    );
    let mut used_cjk = HashSet::new();
    let u1 = unique_filename_with_bytes(
        &cjk,
        "mp3",
        MAX_FILENAME_STEM_CHARS,
        cjk_bytes,
        &mut used_cjk,
    );
    let u2 = unique_filename_with_bytes(
        &cjk,
        "mp3",
        MAX_FILENAME_STEM_CHARS,
        cjk_bytes,
        &mut used_cjk,
    );
    assert_ne!(u1, u2);
    assert!(format!("{u2}.part").len() <= MAX_FILENAME_BYTES);
}

#[test]
fn write_tags_atomic_handles_round_trip_cancel_and_null_id3_lang() {
    let dir = std::env::temp_dir().join(format!("libreget_rj_tag_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let flac_path = dir.join("test.flac");
    let flac_bytes = synthetic_flac();
    std::fs::write(&flac_path, &flac_bytes).unwrap();

    let meta = RjAudioMeta {
        title: "Padeshah".into(),
        artist: "Sami Beigi".into(),
        album: Some("Padeshah".into()),
        album_artist: Some("Sami Beigi".into()),
        track_number: Some(1),
        track_total: Some(9),
        year: Some(2018),
        comment: Some("Tracklist line".into()),
        lyrics: Some("دوستت دارم".into()),
        source_url: Some("https://rj.app/m/test".into()),
        cover_url: None,
    };

    // Cancelled write leaves original file untouched and leaves no temp file.
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(write_tags_atomic(&flac_path, &meta, None, Some(&cancel)).is_err());
    assert_eq!(std::fs::read(&flac_path).unwrap(), flac_bytes);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    // Normal atomic write succeeds and cleans up sibling temp file.
    let jpeg = fake_jpeg();
    let mime = sniff_image_mime(&jpeg).unwrap();
    write_tags_atomic(
        &flac_path,
        &meta,
        Some((Arc::from(jpeg.clone()), mime.clone())),
        None,
    )
    .unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let reread = lofty::read_from_path(&flac_path).unwrap();
    let tag = reread.primary_tag().unwrap();
    assert_eq!(tag.title().as_deref(), Some("Padeshah"));
    assert_eq!(tag.get_string(ItemKey::UnsyncLyrics), Some("دوستت دارم"));
    assert_eq!(tag.pictures()[0].pic_type(), PictureType::CoverFront);
    assert_eq!(tag.pictures()[0].data(), jpeg.as_slice());

    // ID3v2.3 null COMM language sanitization.
    let mp3_path = dir.join("null_lang.mp3");
    std::fs::write(&mp3_path, synthetic_id3v23_mp3_with_null_comm_lang()).unwrap();
    let before = lofty::read_from_path(&mp3_path).unwrap();
    assert!(before
        .save_to_path(&mp3_path, WriteOptions::default())
        .is_err());
    drop(before);

    let mp3_meta = RjAudioMeta {
        title: "Jorm".into(),
        artist: "Ahllam".into(),
        album: Some("Singles".into()),
        album_artist: Some("Ahllam".into()),
        track_number: Some(1),
        track_total: Some(1),
        year: Some(2026),
        comment: None,
        lyrics: Some("دوستت دارم".into()),
        source_url: Some("https://rj.app/m/zE1gnaal".into()),
        cover_url: None,
    };
    write_tags_atomic(
        &mp3_path,
        &mp3_meta,
        Some((Arc::from(jpeg.clone()), mime.clone())),
        None,
    )
    .unwrap();
    let after = lofty::read_from_path(&mp3_path).unwrap();
    let after_tag = after.primary_tag().unwrap();
    assert!(after_tag
        .items()
        .all(|i| i.lang().iter().all(|b| b.is_ascii_alphabetic())));
    let comm = after_tag
        .items()
        .find(|i| i.key() == ItemKey::Comment)
        .unwrap();
    assert_eq!(*comm.lang(), lofty::tag::items::UNKNOWN_LANGUAGE);
    assert_eq!(
        after_tag.get_locators(ItemKey::AudioFileUrl).next(),
        Some("https://rj.app/m/zE1gnaal")
    );

    // Cover-only write (embed_metadata = false, embed_thumbnail = true) must not add title/artist/lyrics.
    let cover_only = dir.join("cover_only.flac");
    std::fs::write(&cover_only, &flac_bytes).unwrap();
    super::tagging::write_tags_atomic_opts(
        &cover_only,
        None,
        Some((Arc::from(jpeg.clone()), mime)),
        None,
    )
    .unwrap();
    let co_after = lofty::read_from_path(&cover_only).unwrap();
    let co_tag = co_after.primary_tag().unwrap();
    assert!(co_tag.title().is_none());
    assert!(co_tag.artist().is_none());
    assert_eq!(co_tag.picture_count(), 1);

    // Copy error must not leave any stray .rj_* sibling temp file behind.
    let missing = dir.join("does_not_exist.flac");
    assert!(super::tagging::write_tags_atomic_opts(&missing, Some(&mp3_meta), None, None).is_err());
    let stray: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".rj_"))
        .collect();
    assert!(stray.is_empty(), "left stray temp files: {stray:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn spawn_forwarder_preserves_phase_and_single_item_metrics() {
    let (item_tx, item_rx) = mpsc::channel(8);
    let (out_tx, mut out_rx) = mpsc::channel(8);
    let fwd = spawn_forwarder(0, 1, 0, item_rx, out_tx);
    item_tx
        .send(ProgressUpdate {
            percent: 50.0,
            downloaded_bytes: Some(500),
            total_bytes: Some(1000),
            speed_bps: Some(250.0),
            eta_seconds: Some(2),
            phase: Some("finalizing".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    drop(item_tx);
    let _ = fwd.await;
    let msg = out_rx.recv().await.unwrap();
    assert_eq!(msg.phase.as_deref(), Some("finalizing"));
    assert_eq!(msg.total_bytes, Some(1000));
    assert_eq!(msg.eta_seconds, Some(2));
    assert_eq!(msg.downloaded_bytes, Some(500));

    // For multi-item collections, phase is forwarded while per-item total/eta are suppressed.
    let (item_tx2, item_rx2) = mpsc::channel(8);
    let (out_tx2, mut out_rx2) = mpsc::channel(8);
    let fwd2 = spawn_forwarder(1, 3, 2000, item_rx2, out_tx2);
    item_tx2
        .send(ProgressUpdate {
            percent: 50.0,
            downloaded_bytes: Some(500),
            total_bytes: Some(1000),
            eta_seconds: Some(2),
            phase: Some("finalizing".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    drop(item_tx2);
    let _ = fwd2.await;
    let msg2 = out_rx2.recv().await.unwrap();
    assert_eq!(msg2.phase.as_deref(), Some("finalizing"));
    assert_eq!(msg2.total_bytes, None);
    assert_eq!(msg2.eta_seconds, None);
    assert_eq!(msg2.downloaded_bytes, Some(2500));
}

#[tokio::test]
async fn mock_http_cloudflare_html_and_single_encoding() {
    let (base, seen, _srv) = spawn_mock_server(|path| {
        if path.contains("cf-hdr") {
            MockResponse::text("403 Forbidden", "text/html", "blocked")
                .with_header("cf-mitigated", "challenge")
        } else if path.contains("cf-body") {
            MockResponse::text(
                "403 Forbidden",
                "text/html",
                "<html><title>Just a moment...</title>Cloudflare</html>",
            )
        } else if path.contains("plain-403") {
            MockResponse::text("403 Forbidden", "text/plain", "denied")
        } else if path.contains("html-200") {
            MockResponse::text("200 OK", "text/html", "<html><body>oops</body></html>")
        } else if path.contains("cf-200") {
            MockResponse::text(
                "200 OK",
                "text/html",
                "<html><title>Just a moment...</title>Cloudflare</html>",
            )
        } else if path.starts_with("/mp3?id=my%20song") {
            MockResponse::json(
                r#"{"id":1,"artist":"A","song":"My Song","permlink":"my song","link":"https://host.media-rj.com/media/mp3/mp3-256/1.mp3"}"#,
            )
        } else if path.starts_with("/mp3?id=%D8%B3%D9%84%D8%A7%D9%85") {
            MockResponse::json(
                r#"{"id":2,"artist":"A","song":"سلام","permlink":"سلام","link":"https://host.media-rj.com/media/mp3/mp3-256/2.mp3"}"#,
            )
        } else {
            MockResponse::text("404 Not Found", "application/json", "{}")
        }
    })
    .await;

    let dl = RadioJavanDownloader::with_api_base(base);

    let err_cf_hdr = dl
        .get_media_info("https://play.radiojavan.com/song/cf-hdr")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_cf_hdr).0,
        "blocked_source"
    );

    let err_cf_body = dl
        .get_media_info("https://play.radiojavan.com/song/cf-body")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_cf_body).0,
        "blocked_source"
    );

    let err_plain_403 = dl
        .get_media_info("https://play.radiojavan.com/song/plain-403")
        .await
        .unwrap_err()
        .to_string();
    assert!(err_plain_403.contains("HTTP 403"));

    let err_html = dl
        .get_media_info("https://play.radiojavan.com/song/html-200")
        .await
        .unwrap_err()
        .to_string();
    assert_ne!(
        crate::core::errors::classify_download_error(&err_html).0,
        "blocked_source",
        "generic HTML 200 without CF markers must not be classified as Cloudflare: {err_html}"
    );

    let err_cf_200 = dl
        .get_media_info("https://play.radiojavan.com/song/cf-200")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_cf_200).0,
        "blocked_source"
    );

    // Percent-encoded URL must arrive at mock API single-encoded (%20, never %2520).
    let info = dl
        .get_media_info("https://play.radiojavan.com/song/my%20song")
        .await
        .unwrap();
    assert_eq!(info.title, "A - My Song");
    let non_ascii = dl
        .get_media_info("https://play.radiojavan.com/song/%D8%B3%D9%84%D8%A7%D9%85")
        .await
        .unwrap();
    assert_eq!(non_ascii.title, "A - سلام");

    let paths = seen.lock().unwrap().clone();
    assert!(paths.iter().any(|p| p == "/mp3?id=my%20song"));
    assert!(paths
        .iter()
        .any(|p| p == "/mp3?id=%D8%B3%D9%84%D8%A7%D9%85"));
    assert!(!paths
        .iter()
        .any(|p| p.contains("%2520") || p.contains("%25D8")));
}

#[tokio::test]
async fn mock_http_short_link_error_semantics_and_redirect() {
    let (api_base, _, _api_srv) = spawn_mock_server(|path| {
        if path.starts_with("/mp3?id=ok-album") {
            MockResponse::json(
                r#"{"id":1,"artist":"A","song":"S","album":"Alb","album_tracks":[{"id":1,"artist":"A","song":"S","permlink":"S","link":"https://host.media-rj.com/media/mp3/mp3-256/1.mp3"}]}"#,
            )
        } else {
            MockResponse::text("404 Not Found", "application/json", "{}")
        }
    })
    .await;

    let (short_base, _, _short_srv) = spawn_mock_server(|path| match path {
        "/ma/redir" => MockResponse::text("302 Found", "text/plain", "")
            .with_header("Location", "https://play.radiojavan.com/album/ok-album"),
        "/ma/missing" => MockResponse::text("404 Not Found", "text/plain", "gone"),
        "/ma/cf" => MockResponse::text("403 Forbidden", "text/html", "cf")
            .with_header("cf-mitigated", "challenge"),
        "/ma/splash" => {
            MockResponse::text("200 OK", "text/html", "<html><body>Open app</body></html>")
        }
        _ => MockResponse::text("502 Bad Gateway", "text/plain", "bad"),
    })
    .await;

    let dl = RadioJavanDownloader::with_bases(api_base.clone(), short_base);

    let ok = dl
        .get_playlist_entries("https://rj.app/ma/redir")
        .await
        .unwrap();
    assert_eq!(ok.len(), 1);

    let err_404 = dl
        .get_playlist_entries("https://rj.app/ma/missing")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_404).0,
        "not_found"
    );

    let err_cf = dl
        .get_playlist_entries("https://rj.app/ma/cf")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_cf).0,
        "blocked_source"
    );

    let err_splash = dl
        .get_playlist_entries("https://rj.app/ma/splash")
        .await
        .unwrap_err()
        .to_string();
    let splash_cat = crate::core::errors::classify_download_error(&err_splash).0;
    assert_ne!(
        splash_cat, "restricted",
        "non-CF error must not match 'age'"
    );
    assert_ne!(splash_cat, "blocked_source");

    // Unreachable port (connection refused) must remain retryable, NOT Cloudflare.
    let dead_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_addr = dead_listener.local_addr().unwrap();
    drop(dead_listener);
    let dead_dl = RadioJavanDownloader::with_bases(api_base, format!("http://{dead_addr}"));
    let err_net = dead_dl
        .get_playlist_entries("https://rj.app/ma/any")
        .await
        .unwrap_err()
        .to_string();
    let net_cat = crate::core::errors::classify_download_error(&err_net).0;
    assert!(
        !crate::core::errors::is_terminal_category(net_cat),
        "network error must stay retryable, got {net_cat}: {err_net}"
    );
    assert!(!err_net.to_ascii_lowercase().contains("cloudflare"));
}

#[tokio::test]
async fn mock_http_auto_playlist_fallback_and_error_propagation() {
    let (base, seen, _srv) = spawn_mock_server(|path| match path {
        "/mp3_playlist?id=vid404" => MockResponse::text("404 Not Found", "application/json", "{}"),
        "/mp3_playlist?id=vidempty" => MockResponse::json("[]"),
        "/video_playlist?id=vid404" | "/video_playlist?id=vidempty" => MockResponse::json(
            r#"[{"id":7,"artist":"A","song":"V","permlink":"v","link":"https://host.media-rj.com/media/music_video/hq/v.mp4"}]"#,
        ),
        "/mp3_playlist?id=cfpl" => MockResponse::text("403 Forbidden", "text/html", "cf")
            .with_header("cf-mitigated", "challenge"),
        "/mp3_playlist?id=err500" => {
            MockResponse::text("500 Internal Server Error", "text/plain", "boom")
        }
        _ => MockResponse::text("404 Not Found", "application/json", "{}"),
    })
    .await;

    let dl = RadioJavanDownloader::with_api_base(base);

    let e404 = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/vid404")
        .await
        .unwrap();
    assert_eq!(e404.len(), 1);
    assert!(e404[0].url.contains("/video/v"));

    let eempty = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/vidempty")
        .await
        .unwrap();
    assert_eq!(eempty.len(), 1);

    let err_cf = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/cfpl")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_cf).0,
        "blocked_source"
    );
    let err_500 = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/err500")
        .await
        .unwrap_err()
        .to_string();
    assert!(err_500.contains("500"));

    let paths = seen.lock().unwrap().clone();
    assert!(!paths.iter().any(|p| p == "/video_playlist?id=cfpl"));
    assert!(!paths.iter().any(|p| p == "/video_playlist?id=err500"));
}

#[tokio::test]
async fn mock_http_streaming_caps_reject_oversized_api_and_cover_bodies() {
    // 1. Omitted Content-Length on oversized API response (> MAX_API_BYTES).
    let (api_base, _h1) = spawn_raw_stream_server(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
        vec![b'x'; 64 * 1024],
        (MAX_API_BYTES / (64 * 1024)) + 2,
    )
    .await;
    let dl = RadioJavanDownloader::with_api_base(api_base);
    let err = dl
        .get_media_info("https://play.radiojavan.com/song/huge")
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("limit"), "unexpected error: {err}");

    // 2. Omitted Content-Length on oversized cover art (> MAX_COVER_BYTES).
    let (cover_base, cover_hits, _h2) = spawn_raw_stream_server_counting(
        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nConnection: close\r\n\r\n",
        vec![0xFFu8; 64 * 1024],
        (MAX_COVER_BYTES / (64 * 1024)) + 2,
    )
    .await;
    assert!(dl.api.fetch_cover_bytes(&cover_base, None).await.is_none());
    assert_eq!(cover_hits.load(Ordering::SeqCst), 1);

    // 3. Direct unit check of read_body_capped streaming loop via Transfer-Encoding: chunked (no Content-Length).
    let mut chunked_body = Vec::new();
    for _ in 0..4 {
        chunked_body.extend_from_slice(b"400\r\n");
        chunked_body.extend_from_slice(&[b'a'; 1024]);
        chunked_body.extend_from_slice(b"\r\n");
    }
    chunked_body.extend_from_slice(b"0\r\n\r\n");
    let (chunked_base, _h3) = spawn_raw_stream_server(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
        chunked_body,
        1,
    )
    .await;
    let resp = reqwest::get(&chunked_base).await.unwrap();
    assert_eq!(resp.content_length(), None);
    let cap_err = read_body_capped(resp, 2048, Duration::from_secs(5), "test")
        .await
        .unwrap_err();
    assert!(
        cap_err.to_string().contains("limit"),
        "expected streaming cap limit error, got: {cap_err}"
    );

    // 4. Oversized cover served by a LIVE server IS cached as None (hit count increases by exactly 1 across 2 calls);
    //    transient truncated body is NOT cached.
    let mut cache = CoverCache::new();
    let oversized_url = format!("{cover_base}/oversized");
    assert!(dl
        .api
        .fetch_cover_bytes(&oversized_url, Some(&mut cache))
        .await
        .is_none());
    assert!(dl
        .api
        .fetch_cover_bytes(&oversized_url, Some(&mut cache))
        .await
        .is_none());
    assert!(cache.contains_key(&oversized_url));
    assert_eq!(
        cover_hits.load(Ordering::SeqCst),
        2,
        "oversized server must be hit once for step 2 and once (cached) for step 4"
    );

    let (trunc_url, _h4) = spawn_raw_stream_server(
        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 4096\r\nConnection: close\r\n\r\n",
        vec![0xFFu8, 0xD8, 0xFF, 0xE0],
        1,
    )
    .await;
    let mut cache2 = CoverCache::new();
    assert!(dl
        .api
        .fetch_cover_bytes(&trunc_url, Some(&mut cache2))
        .await
        .is_none());
    assert!(
        !cache2.contains_key(&trunc_url),
        "transient truncated cover body must not be cached"
    );
}

#[tokio::test]
async fn mock_http_cover_cache_partial_failures_and_vcodec_none() {
    let cover_hits = Arc::new(AtomicUsize::new(0));
    let cover_hits_srv = Arc::clone(&cover_hits);
    let jpeg = fake_jpeg();
    let flac = synthetic_flac();

    let (base, _, _srv) = spawn_mock_server(move |path| {
        if path == "/cover.jpg" {
            cover_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::bytes("200 OK", "image/jpeg", jpeg.clone())
        } else if path == "/cover-404.jpg" {
            cover_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("404 Not Found", "text/plain", "nope")
        } else if path == "/good.flac" {
            MockResponse::bytes("200 OK", "audio/flac", flac.clone())
        } else if path == "/missing.flac" {
            MockResponse::text("404 Not Found", "text/plain", "missing")
        } else if path == "/video?id=v1" {
            MockResponse::json(
                r#"{"id":1,"artist":"A","song":"V","permlink":"v1","link":"https://host.media-rj.com/media/music_video/hd/v.mp4"}"#,
            )
        } else {
            MockResponse::text("404 Not Found", "application/json", "{}")
        }
    })
    .await;

    let dl = RadioJavanDownloader::with_api_base(base.clone());

    // vcodec must not fabricate "h264".
    let fmts = dl
        .get_formats("https://play.radiojavan.com/video/v1")
        .await
        .unwrap();
    assert_eq!(fmts[0].vcodec, None);

    // Cover cache serves hits AND 404 misses without re-fetching.
    let mut cache = CoverCache::new();
    let c1 = dl
        .api
        .fetch_cover_bytes(&format!("{base}/cover.jpg"), Some(&mut cache))
        .await;
    let c2 = dl
        .api
        .fetch_cover_bytes(&format!("{base}/cover.jpg"), Some(&mut cache))
        .await;
    let m1 = dl
        .api
        .fetch_cover_bytes(&format!("{base}/cover-404.jpg"), Some(&mut cache))
        .await;
    let m2 = dl
        .api
        .fetch_cover_bytes(&format!("{base}/cover-404.jpg"), Some(&mut cache))
        .await;
    assert!(c1.is_some() && c2.is_some());
    assert_eq!(c1.unwrap().1, MimeType::Jpeg);
    assert!(m1.is_none() && m2.is_none());
    assert_eq!(cover_hits.load(Ordering::SeqCst), 2);

    // Partial collection failure: 1 valid + 1 404 downloads the valid file and reports partial failure.
    let out_dir = std::env::temp_dir().join(format!("libreget_rj_part_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let make_item = |id: &str, title: &str, url: String| super::api::RjItem {
        id: id.into(),
        permlink: id.into(),
        kind: RjItemKind::Song,
        display_title: title.into(),
        author: "A".into(),
        duration_seconds: Some(10.0),
        thumbnail_url: None,
        canonical_url: format!("https://play.radiojavan.com/song/{id}"),
        streams: vec![RjMediaStream {
            format_id: "mp3-256".into(),
            label: "MP3 256".into(),
            ext: "mp3".into(),
            url,
            width: 0,
            height: 0,
            tbr_kbps: Some(256.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        }],
        audio_meta: None,
        track_number: None,
        needs_full_meta: false,
    };
    let col = super::api::RjCollection {
        title: "Mix".into(),
        author: "A".into(),
        thumbnail_url: None,
        items: vec![
            make_item("1", "Good", format!("{base}/good.flac")),
            make_item("2", "Bad", format!("{base}/missing.flac")),
        ],
        album_urls: Vec::new(),
        is_album: false,
    };
    let mut opts = sample_opts(None, None, None);
    opts.output_dir = out_dir.clone();
    let empty = HashSet::new();
    let (tx, _rx) = mpsc::channel(32);
    let res = dl
        .download_items_into_dir(col, &out_dir, &empty, &mut cache, &opts, tx)
        .await
        .expect("partial success returns downloaded item");
    assert!(res.file_path.exists());
    assert!(res.file_size_bytes > 0);
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn proxy_key_from_tracks_enabled_scheme_and_credentials() {
    use crate::models::settings::ProxySettings;

    let mut proxy = ProxySettings::default();
    assert_eq!(proxy_key_from(&proxy), None);

    proxy.enabled = true;
    proxy.host = String::new();
    assert_eq!(proxy_key_from(&proxy), None);

    proxy.host = "127.0.0.1".into();
    proxy.port = 8080;
    proxy.proxy_type = "http".into();
    assert_eq!(
        proxy_key_from(&proxy).as_deref(),
        Some("http://127.0.0.1:8080")
    );

    proxy.proxy_type = "socks5".into();
    proxy.username = "u".into();
    proxy.password = "p".into();
    assert_eq!(
        proxy_key_from(&proxy).as_deref(),
        Some("socks5://u:p@127.0.0.1:8080")
    );

    proxy.proxy_type = "https".into();
    proxy.username.clear();
    assert_eq!(
        proxy_key_from(&proxy).as_deref(),
        Some("https://127.0.0.1:8080")
    );
}

#[tokio::test]
async fn mock_http_large_cf_bodies_transient_503_and_proxy_routing() {
    let huge_cf = format!(
        "<html><title>Just a moment...</title>Cloudflare {}</html>",
        "x".repeat(90 * 1024)
    );
    let huge_cf_api = huge_cf.clone();
    let huge_cf_short = huge_cf;
    let cover_503_hits = Arc::new(AtomicUsize::new(0));
    let cover_503_srv = Arc::clone(&cover_503_hits);
    let jpeg = fake_jpeg();

    let api_403_503 =
        |status: &'static str, body: &str| MockResponse::text(status, "text/plain", body);
    let (api_base, seen, _api_srv) = spawn_mock_server(move |path| match path {
        "/mp3?id=huge-cf" => MockResponse::text("403 Forbidden", "text/html", &huge_cf_api),
        "/mp3?id=plain-503" => api_403_503("503 Service Unavailable", "maintenance"),
        "/mp3?id=gone-410" => api_403_503("410 Gone", "gone"),
        "/mp3_playlist?id=unparseable" => {
            MockResponse::json(r#"[{"id":1,"artist":"A","song":"Locked","premium_only":true}]"#)
        }
        "/cover-503.jpg" => {
            let n = cover_503_srv.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                MockResponse::text("503 Service Unavailable", "text/plain", "retry me")
            } else {
                MockResponse::bytes("200 OK", "image/jpeg", jpeg.clone())
            }
        }
        _ => MockResponse::text("404 Not Found", "application/json", "{}"),
    })
    .await;

    let (short_base, _, _short_srv) = spawn_mock_server(move |path| match path {
        "/ma/plain-503" => {
            MockResponse::text("503 Service Unavailable", "text/plain", "maintenance")
        }
        "/ma/plain-403" => MockResponse::text("403 Forbidden", "text/plain", "denied"),
        "/ma/huge-cf-503" => {
            MockResponse::text("503 Service Unavailable", "text/html", &huge_cf_short)
        }
        "/ma/redir-cf" => MockResponse::text("302 Found", "text/plain", "").with_header(
            "Location",
            "https://play.radiojavan.com/cdn-cgi/challenge-platform/foo",
        ),
        _ => MockResponse::text("404 Not Found", "text/plain", "gone"),
    })
    .await;

    let dl = RadioJavanDownloader::with_bases(api_base.clone(), short_base);

    // Large (>64 KiB) Cloudflare 403 body without cf-mitigated header must still be blocked_source.
    let err_huge_api = dl
        .get_media_info("https://play.radiojavan.com/song/huge-cf")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_huge_api).0,
        "blocked_source"
    );

    let err_api_503 = dl
        .get_media_info("https://play.radiojavan.com/song/plain-503")
        .await
        .unwrap_err()
        .to_string();
    assert!(!crate::core::errors::is_terminal_category(
        crate::core::errors::classify_download_error(&err_api_503).0
    ));
    let err_api_410 = dl
        .get_media_info("https://play.radiojavan.com/song/gone-410")
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&err_api_410).0,
        "not_found"
    );

    // Plain 503 on short link must stay retryable, NOT terminal Cloudflare.
    let err_503 = dl
        .get_playlist_entries("https://rj.app/ma/plain-503")
        .await
        .unwrap_err()
        .to_string();
    let cat_503 = crate::core::errors::classify_download_error(&err_503).0;
    assert!(
        !crate::core::errors::is_terminal_category(cat_503),
        "plain 503 must stay retryable, got {cat_503}: {err_503}"
    );
    assert!(!err_503.to_ascii_lowercase().contains("cloudflare"));

    // Plain 403 without CF markers must not falsely claim Cloudflare.
    let err_403 = dl
        .get_playlist_entries("https://rj.app/ma/plain-403")
        .await
        .unwrap_err()
        .to_string();
    assert!(!err_403.to_ascii_lowercase().contains("cloudflare"));

    // Large (>64 KiB) Cloudflare 503 body and cdn-cgi redirect must be blocked_source.
    for short_url in [
        "https://rj.app/ma/huge-cf-503",
        "https://rj.app/ma/redir-cf",
    ] {
        let err = dl
            .get_playlist_entries(short_url)
            .await
            .unwrap_err()
            .to_string();
        assert_eq!(
            crate::core::errors::classify_download_error(&err).0,
            "blocked_source",
            "expected blocked_source for {short_url}, got: {err}"
        );
    }

    // Non-empty AutoPlaylist whose mp3 items are premium-only must surface that error instead of video_playlist 404.
    let err_pl = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/unparseable")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err_pl.contains("requires a Radio Javan Premium account"),
        "expected mp3 playlist premium error, got: {err_pl}"
    );
    assert_eq!(
        crate::core::errors::classify_download_error(&err_pl).0,
        "blocked_source"
    );
    assert!(!seen
        .lock()
        .unwrap()
        .iter()
        .any(|p| p == "/video_playlist?id=unparseable"));

    // Transient 503 on cover art must not poison CoverCache; retry fetches the JPEG.
    let mut cache = CoverCache::new();
    let cover_url = format!("{api_base}/cover-503.jpg");
    assert!(dl
        .api
        .fetch_cover_bytes(&cover_url, Some(&mut cache))
        .await
        .is_none());
    let retried = dl.api.fetch_cover_bytes(&cover_url, Some(&mut cache)).await;
    assert_eq!(retried.unwrap().1, MimeType::Jpeg);
    assert_eq!(cover_503_hits.load(Ordering::SeqCst), 2);

    // Runtime proxy rebuild: clients_for rebuilds when ProxySettings changes and routes HTTP traffic through proxy.
    use crate::models::settings::ProxySettings;
    let proxy_hits = Arc::new(AtomicUsize::new(0));
    let proxy_hits_srv = Arc::clone(&proxy_hits);
    let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_addr = proxy_listener.local_addr().unwrap();
    let _proxy_srv = tokio::spawn(async move {
        if let Ok((mut sock, _)) = proxy_listener.accept().await {
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            if n > 0 {
                let req = String::from_utf8_lossy(&buf[..n]);
                if req.starts_with("GET http://proxy-target.invalid/test ") {
                    proxy_hits_srv.fetch_add(1, Ordering::SeqCst);
                }
                let body = r#"{"ok":true}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        }
    });

    let _ = dl.api.clients_for(&ProxySettings::default()).await.unwrap();
    assert_eq!(dl.api.cached_proxy_key().await, None);
    let proxy_cfg = ProxySettings {
        enabled: true,
        proxy_type: "http".into(),
        host: "127.0.0.1".into(),
        port: proxy_addr.port(),
        ..Default::default()
    };
    let (proxied_client, _media_client, _no_redirect_client) =
        dl.api.clients_for(&proxy_cfg).await.unwrap();
    assert_eq!(
        dl.api.cached_proxy_key().await.as_deref(),
        Some(format!("http://127.0.0.1:{}", proxy_addr.port()).as_str())
    );
    let resp = proxied_client
        .get("http://proxy-target.invalid/test")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert_eq!(proxy_hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn mock_http_albums_dedup_shared_cover_concurrency_and_cancel() {
    let cover_hits = Arc::new(AtomicUsize::new(0));
    let cover_hits_srv = Arc::clone(&cover_hits);
    let active_enrich = Arc::new(AtomicUsize::new(0));
    let max_enrich = Arc::new(AtomicUsize::new(0));
    let active_srv = Arc::clone(&active_enrich);
    let max_srv = Arc::clone(&max_enrich);
    let jpeg = fake_jpeg();
    let mp3 = synthetic_id3v23_mp3_with_null_comm_lang();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let base_srv = base.clone();

    let _srv = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let cover_hits = Arc::clone(&cover_hits_srv);
            let active = Arc::clone(&active_srv);
            let max_seen = Arc::clone(&max_srv);
            let jpeg = jpeg.clone();
            let mp3 = mp3.clone();
            let base = base_srv.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let path = String::from_utf8_lossy(&buf[..n])
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();

                let (status, ct, body): (&str, &str, Vec<u8>) = if path == "/shared-cover.jpg" {
                    cover_hits.fetch_add(1, Ordering::SeqCst);
                    ("200 OK", "image/jpeg", jpeg)
                } else if path == "/track.mp3" {
                    ("200 OK", "audio/mpeg", mp3)
                } else if path == "/artist?query=dup" {
                    let body = serde_json::json!({
                        "artist": "Dup",
                        "albums": [
                            { "id": 1, "artist": "Dup", "song": "L1", "album": { "album": "Same Title", "artist": "Dup", "permlink": "dup-a1" } },
                            { "id": 2, "artist": "Dup", "song": "L2", "album": { "album": "same title", "artist": "Dup", "permlink": "dup-a2" } }
                        ]
                    })
                    .to_string();
                    ("200 OK", "application/json", body.into_bytes())
                } else if path == "/mp3?id=dup-a1" || path == "/mp3?id=dup-a2" {
                    let is_first = path.ends_with("dup-a1");
                    let title = if is_first { "Same Title" } else { "same title" };
                    let count = if is_first { 5 } else { 1 };
                    let tracks: Vec<_> = (1..=count)
                        .map(|i| {
                            let tid = if is_first { i } else { 10 + i };
                            serde_json::json!({
                                "id": tid,
                                "artist": "Dup",
                                "song": format!("T{tid}"),
                                "permlink": format!("t{tid}"),
                                "link": format!("{base}/track.mp3"),
                                "photo_large": format!("{base}/shared-cover.jpg")
                            })
                        })
                        .collect();
                    let body = serde_json::json!({
                        "id": if is_first { 1 } else { 2 },
                        "artist": "Dup",
                        "album": title,
                        "album_tracks": tracks
                    })
                    .to_string();
                    ("200 OK", "application/json", body.into_bytes())
                } else if path.starts_with("/mp3?id=t") {
                    let cur = active.fetch_add(1, Ordering::SeqCst) + 1;
                    max_seen.fetch_max(cur, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(80)).await;
                    active.fetch_sub(1, Ordering::SeqCst);
                    let id = path.trim_start_matches("/mp3?id=t");
                    let body = serde_json::json!({
                        "id": id,
                        "artist": "Dup",
                        "song": format!("T{id}"),
                        "permlink": format!("t{id}"),
                        "lyric": "lyrics",
                        "link": format!("{base}/track.mp3"),
                        "photo_large": format!("{base}/shared-cover.jpg")
                    })
                    .to_string();
                    ("200 OK", "application/json", body.into_bytes())
                } else if path == "/mp3?id=slow-album" {
                    let tracks: Vec<_> = (1..=4)
                        .map(|i| {
                            serde_json::json!({
                                "id": i,
                                "artist": "Slow",
                                "song": format!("S{i}"),
                                "permlink": format!("slow{i}"),
                                "link": format!("{base}/track.mp3")
                            })
                        })
                        .collect();
                    let body = serde_json::json!({
                        "id": 99,
                        "artist": "Slow",
                        "album": "Slow",
                        "album_tracks": tracks
                    })
                    .to_string();
                    ("200 OK", "application/json", body.into_bytes())
                } else if path.starts_with("/mp3?id=slow") {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    ("404 Not Found", "application/json", b"{}".to_vec())
                } else {
                    ("404 Not Found", "application/json", b"{}".to_vec())
                };

                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            });
        }
    });

    let dl = RadioJavanDownloader::with_api_base(base);
    let out_dir = std::env::temp_dir().join(format!("libreget_rj_albums_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).unwrap();

    // 1. Two colliding album titles get unique subdirs, shared cover fetched once, enrich <= 4.
    let mut opts = sample_opts(None, None, None);
    opts.output_dir = out_dir.clone();
    let info = MediaInfo {
        title: "Dup - Albums".into(),
        author: "Dup".into(),
        platform: "radiojavan".into(),
        duration_seconds: None,
        thumbnail_url: None,
        available_qualities: Vec::new(),
        media_type: MediaType::Playlist,
        file_size_bytes: None,
    };
    let (tx, _rx) = mpsc::channel(64);
    let res = dl
        .download_collection(
            &RjTarget::Artist {
                name: "dup".into(),
                tab: ArtistTab::Albums,
            },
            &info,
            &opts,
            tx,
        )
        .await
        .expect("colliding albums download");
    let subdirs: Vec<_> = std::fs::read_dir(&res.file_path)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        subdirs.len(),
        2,
        "expected 2 unique subdirs, got {subdirs:?}"
    );
    assert!(subdirs.iter().any(|n| n.contains("(2)")));
    assert_eq!(cover_hits.load(Ordering::SeqCst), 1);
    for dir_name in &subdirs {
        let first_mp3 = std::fs::read_dir(res.file_path.join(dir_name))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("mp3"))
            .expect("downloaded mp3");
        let tagged = lofty::read_from_path(&first_mp3).unwrap();
        let tag = tagged.primary_tag().unwrap();
        assert_eq!(
            tag.pictures().len(),
            1,
            "expected embedded cover in {first_mp3:?}"
        );
        assert_eq!(tag.pictures()[0].pic_type(), PictureType::CoverFront);
    }
    assert!(
        max_enrich.load(Ordering::SeqCst) <= ENRICH_CONCURRENCY,
        "enrichment exceeded bound: {}",
        max_enrich.load(Ordering::SeqCst)
    );
    assert!(max_enrich.load(Ordering::SeqCst) >= 2);

    // 2. Cancellation during enrichment chunk returns promptly instead of waiting 10s.
    let mut cancel_opts = sample_opts(None, None, None);
    cancel_opts.output_dir = out_dir.clone();
    let cancel_token = cancel_opts.cancel_token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        cancel_token.cancel();
    });
    let (tx2, _rx2) = mpsc::channel(16);
    let started = std::time::Instant::now();
    let cancel_err = dl
        .download_collection(
            &RjTarget::Album("slow-album".into()),
            &info,
            &cancel_opts,
            tx2,
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(cancel_err.contains("cancelled"), "unexpected: {cancel_err}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "cancellation stalled for {:?}",
        started.elapsed()
    );

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[tokio::test]
#[ignore = "live network check against www.radiojavan.com/api2"]
async fn live_radiojavan_all_sample_urls() {
    let dl = RadioJavanDownloader::new();

    let pod = dl
        .get_media_info("https://play.radiojavan.com/podcast/yalda-mix-2026-deejay-al")
        .await
        .expect("podcast info");
    assert_eq!(pod.media_type, MediaType::Audio);
    assert!(pod.title.contains("Yalda Mix 2026"));

    let song = dl
        .get_media_info("https://play.radiojavan.com/song/ahllam-jorm")
        .await
        .expect("song info");
    assert_eq!(song.media_type, MediaType::Audio);
    assert!(song.title.contains("Jorm"));
    let song_formats = dl
        .get_formats("https://play.radiojavan.com/song/ahllam-jorm")
        .await
        .expect("song formats");
    assert!(song_formats.iter().any(|f| f.ext == "mp3"));
    assert!(song_formats.iter().any(|f| f.ext == "m4a"));

    let vid = dl
        .get_media_info("https://play.radiojavan.com/video/sasy-zakaria")
        .await
        .expect("video info");
    assert_eq!(vid.media_type, MediaType::Video);
    let vid_formats = dl
        .get_formats("https://play.radiojavan.com/video/sasy-zakaria")
        .await
        .expect("video formats");
    assert_eq!(vid_formats[0].format_id, "4k");
    assert_eq!(vid_formats[0].height, Some(2160));
    assert_eq!(vid_formats[0].vcodec, None);

    let show_entries = dl
        .get_playlist_entries("https://play.radiojavan.com/podcast/show/4-Shanbe-Soori-Mix")
        .await
        .expect("podcast show entries");
    assert!(!show_entries.is_empty());

    let pl_entries = dl
        .get_playlist_entries("https://play.radiojavan.com/playlist/mp3/301b2173e6e9")
        .await
        .expect("playlist entries");
    assert!(!pl_entries.is_empty());
    assert_eq!(pl_entries[8].index, 9);
    assert!(!pl_entries[8].title.starts_with("05 - "));

    let artist_entries = dl
        .get_playlist_entries("https://play.radiojavan.com/artist/sami+beigi")
        .await
        .expect("artist entries");
    assert!(!artist_entries.is_empty());
    let album_entries = dl
        .get_playlist_entries("https://play.radiojavan.com/album/Sami-Beigi-Padeshah")
        .await
        .expect("album entries");
    assert_eq!(album_entries.len(), 9);
    let party_life = dl
        .get_playlist_entries("https://play.radiojavan.com/album/Deejay-Al-Party-Life")
        .await
        .expect("party life album entries");
    assert_eq!(party_life.len(), 6);

    let short_song = dl
        .get_media_info("https://rj.app/m/zE1gnaal")
        .await
        .expect("short song");
    assert!(short_song.title.contains("Jorm"));
}

#[test]
fn url_trailing_dot_decoded_discriminators_and_malformed_percent() {
    assert!(RadioJavanDownloader::is_radiojavan_url(
        "https://play.radiojavan.com./song/ahllam-jorm"
    ));
    assert!(RadioJavanDownloader::is_radiojavan_url(
        "https://rj.app./m/zE1gnaal"
    ));
    assert!(!RadioJavanDownloader::is_radiojavan_url(
        "https://play.radiojavan.com../song/ahllam-jorm"
    ));
    assert_eq!(
        parse_target("https://www.radiojavan.com./mp3s/%61lbum/Sami-Beigi-Padeshah"),
        Some(RjTarget::Album("Sami-Beigi-Padeshah".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/%73ong/ahllam-jorm"),
        Some(RjTarget::Song("ahllam-jorm".into()))
    );
    assert_eq!(
        parse_target("https://play.radiojavan.com/artist/sami+beigi/%76ideos"),
        Some(RjTarget::Artist {
            name: "sami beigi".into(),
            tab: ArtistTab::Videos,
        })
    );
    for bad in [
        "https://play.radiojavan.com/song/%ZZ",
        "https://play.radiojavan.com/song/abc%2",
        "https://play.radiojavan.com/song/%FF",
        "https://play.radiojavan.com/song/foo%00bar",
        "https://play.radiojavan.com/artist/foo/%ZZ",
        "https://play.radiojavan.com../song/foo",
    ] {
        assert_eq!(parse_target(bad), None, "expected None for {bad}");
    }
}

#[test]
fn target_audio_ext_and_short_temp_path_and_duration_and_premium_collections() {
    assert_eq!(current_embed_prefs(), EmbedPrefs::default());
    assert_eq!(target_audio_ext(None).unwrap(), "m4a");
    assert_eq!(target_audio_ext(Some("  ")).unwrap(), "m4a");
    for (input, expected) in [
        ("mp3", "mp3"),
        ("MP3", "mp3"),
        ("aac", "m4a"),
        ("m4a", "m4a"),
        ("flac", "flac"),
        ("wav", "wav"),
        ("opus", "opus"),
        ("ogg", "ogg"),
    ] {
        assert_eq!(target_audio_ext(Some(input)).unwrap(), expected);
    }
    assert!(target_audio_ext(Some("bogus")).is_err());

    let normal_tmp = short_temp_path(Path::new("C:\\music"), ".rj_v_", ".v", "mp4");
    assert!(normal_tmp
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with(".rj_v_"));
    let long_dir = PathBuf::from(format!("C:\\{}", "a".repeat(245)));
    let compact_tmp = short_temp_path(&long_dir, ".rj_v_", ".v", "mp4");
    assert!(compact_tmp
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with(".v"));

    // parse_duration accepts numeric and string durations, rejects non-positive / non-finite.
    assert_eq!(
        super::api::parse_duration(Some(&serde_json::json!(123.5))),
        Some(123.5)
    );
    assert_eq!(
        super::api::parse_duration(Some(&serde_json::json!(" 210.25 "))),
        Some(210.25)
    );
    for bad in [
        serde_json::json!(0),
        serde_json::json!(-12),
        serde_json::json!("0"),
        serde_json::json!("-3.5"),
        serde_json::json!("NaN"),
        serde_json::json!("inf"),
        serde_json::json!("abc"),
        serde_json::json!(null),
    ] {
        assert_eq!(super::api::parse_duration(Some(&bad)), None, "{bad}");
    }

    // All-premium collections classify as blocked_source.
    let prem_track = serde_json::json!({"id": 1, "artist": "A", "song": "P", "premium_only": true});
    let bad_track = serde_json::json!({"id": 2, "artist": "A", "song": "B"});
    let alb_err = parse_album_collection(
        &serde_json::json!({"id": 10, "album": "VIP", "album_tracks": [prem_track.clone()]}),
        "vip",
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&alb_err).0,
        "blocked_source"
    );
    let show_err = parse_podcast_show_collection(
        &serde_json::json!({"title": "VIP Show", "podcasts": [prem_track.clone()]}),
        "vip-show",
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&show_err).0,
        "blocked_source"
    );
    let pl_err = parse_playlist_collection(
        &serde_json::json!([prem_track.clone()]),
        "vip-pl",
        RjItemKind::Song,
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&pl_err).0,
        "blocked_source"
    );
    let mixed_pl_err = parse_playlist_collection(
        &serde_json::json!([prem_track.clone(), bad_track]),
        "mixed-pl",
        RjItemKind::Song,
    )
    .unwrap_err()
    .to_string();
    assert_ne!(
        crate::core::errors::classify_download_error(&mixed_pl_err).0,
        "blocked_source"
    );
    let artist_err = parse_artist_collection(
        &serde_json::json!({"artist": "VIP Artist", "mp3s": [prem_track]}),
        "vip-artist",
        ArtistTab::Songs,
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        crate::core::errors::classify_download_error(&artist_err).0,
        "blocked_source"
    );
}

#[test]
fn write_tags_atomic_supports_flac_vorbis_comments_and_cover() {
    let dir = std::env::temp_dir().join(format!("libreget_rj_flac_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let flac_path = dir.join("track.flac");
    std::fs::write(&flac_path, synthetic_flac()).unwrap();

    let meta = RjAudioMeta {
        title: "Mirage".into(),
        artist: "Test Artist".into(),
        album: Some("Test Album".into()),
        album_artist: Some("Album Artist".into()),
        track_number: Some(2),
        track_total: Some(9),
        year: Some(2026),
        comment: Some("Tracklist".into()),
        lyrics: Some("Sample lyrics".into()),
        source_url: Some("https://play.radiojavan.com/song/mirage".into()),
        cover_url: None,
    };
    write_tags_atomic(
        &flac_path,
        &meta,
        Some((Arc::from(fake_jpeg()), MimeType::Jpeg)),
        None,
    )
    .expect("flac tagging succeeds");

    let tagged = lofty::read_from_path(&flac_path).unwrap();
    let tag = tagged.primary_tag().unwrap();
    assert_eq!(tag.title().as_deref(), Some("Mirage"));
    assert_eq!(tag.artist().as_deref(), Some("Test Artist"));
    assert_eq!(tag.album().as_deref(), Some("Test Album"));
    assert_eq!(tag.track(), Some(2));
    assert_eq!(tag.track_total(), Some(9));
    assert_eq!(tag.pictures().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn mock_http_short_link_encoding_location_rules_and_cover_transient_statuses() {
    let transient_hits = Arc::new(AtomicUsize::new(0));
    let transient_hits_srv = Arc::clone(&transient_hits);
    let (short_base, seen_short, _short_srv) = spawn_mock_server(move |path| match path {
        "/ma/root-rel" => MockResponse::text("302 Found", "text/plain", "")
            .with_header("Location", "/album/ok-album"),
        "/ma/proto-rel" => MockResponse::text("302 Found", "text/plain", "")
            .with_header("Location", "//evil.example/album/bad"),
        "/ma/ok-with-loc" => MockResponse::text("200 OK", "text/html", "<html>not redirect</html>")
            .with_header("Location", "https://play.radiojavan.com/album/ok-album"),
        p if p.starts_with("/ma/") => MockResponse::text("404 Not Found", "text/plain", "gone"),
        "/cov-403" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("403 Forbidden", "text/plain", "denied")
        }
        "/cov-407" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("407 Proxy Authentication Required", "text/plain", "auth")
        }
        "/cov-408" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("408 Request Timeout", "text/plain", "timeout")
        }
        "/cov-425" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("425 Too Early", "text/plain", "early")
        }
        "/cov-429" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("429 Too Many Requests", "text/plain", "slow down")
        }
        "/cov-404" => {
            transient_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::text("404 Not Found", "text/plain", "missing")
        }
        _ => MockResponse::text("404 Not Found", "text/plain", "nope"),
    })
    .await;

    let dl = RadioJavanDownloader::with_bases(short_base.clone(), short_base.clone());

    // Code containing reserved characters must be percent-encoded (no path/query injection).
    let _ = dl
        .api
        .resolve_short_target(RjTarget::ShortAlbum("../admin?x=1#f".into()))
        .await;
    let paths = seen_short.lock().unwrap().clone();
    assert!(
        paths.iter().any(|p| p == "/ma/..%2Fadmin%3Fx%3D1%23f"),
        "expected percent-encoded code in {paths:?}"
    );

    // Root-relative Location resolves against PLAY_BASE.
    assert_eq!(
        dl.api
            .resolve_short_target(RjTarget::ShortAlbum("root-rel".into()))
            .await
            .unwrap(),
        RjTarget::Album("ok-album".into())
    );

    // Protocol-relative Location must NOT resolve against PLAY_BASE.
    assert!(dl
        .api
        .resolve_short_target(RjTarget::ShortAlbum("proto-rel".into()))
        .await
        .is_err());

    // Non-3xx response carrying Location must NOT be followed.
    assert!(dl
        .api
        .resolve_short_target(RjTarget::ShortAlbum("ok-with-loc".into()))
        .await
        .is_err());

    // Transient cover HTTP statuses (403, 407, 408, 425, 429) must NOT be permanently cached; 404 MUST be.
    let mut cache = CoverCache::new();
    for code in ["403", "407", "408", "425", "429"] {
        let url = format!("{short_base}/cov-{code}");
        assert!(dl
            .api
            .fetch_cover_bytes(&url, Some(&mut cache))
            .await
            .is_none());
        assert!(
            !cache.contains_key(&url),
            "HTTP {code} cover miss must not be permanently cached"
        );
    }
    let url_404 = format!("{short_base}/cov-404");
    assert!(dl
        .api
        .fetch_cover_bytes(&url_404, Some(&mut cache))
        .await
        .is_none());
    assert!(dl
        .api
        .fetch_cover_bytes(&url_404, Some(&mut cache))
        .await
        .is_none());
    assert!(cache.contains_key(&url_404));
    assert_eq!(transient_hits.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn extract_audio_preserves_existing_mp4_and_embed_prefs_gates_enrich_and_cancel() {
    let enrich_hits = Arc::new(AtomicUsize::new(0));
    let enrich_hits_srv = Arc::clone(&enrich_hits);
    let flac = synthetic_flac();
    let (base, _, _srv) = spawn_mock_server(move |path| {
        if path.starts_with("/mp3?id=song1") {
            enrich_hits_srv.fetch_add(1, Ordering::SeqCst);
            MockResponse::json(
                r#"{"id":1,"artist":"A","song":"S","permlink":"song1","lyric":"hello","link":"https://x.invalid/1.mp3"}"#,
            )
        } else if path == "/audio.flac" {
            MockResponse::bytes("200 OK", "audio/flac", flac.clone())
        } else if path == "/vid.mp4" {
            // Return invalid bytes so extraction fails; pre-existing user .mp4 must survive.
            MockResponse::bytes("200 OK", "video/mp4", b"not-a-real-mp4".to_vec())
        } else if path.starts_with("/video?id=slow") {
            MockResponse::text("500 Internal Server Error", "text/plain", "slow")
        } else {
            MockResponse::text("404 Not Found", "application/json", "{}")
        }
    })
    .await;

    let dl = RadioJavanDownloader::with_api_base(base.clone());
    let out_dir = std::env::temp_dir().join(format!("libreget_rj_safety_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).unwrap();

    // 1. Pre-existing user .mp4 must NOT be overwritten or deleted during video audio-only extraction.
    let existing_mp4 = out_dir.join("Artist - Track.mp4");
    std::fs::write(&existing_mp4, b"USER_ORIGINAL_VIDEO").unwrap();
    let final_mp3 = out_dir.join("Artist - Track.mp3");
    let (temp_vp, temp_guard) = plan_download_path(&out_dir, &final_mp3, true, "mp4");
    assert_ne!(temp_vp, existing_mp4);
    assert_ne!(temp_vp, final_mp3);
    assert!(temp_vp
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with(".rj_v_"));
    std::fs::write(&temp_vp, b"TEMP_VIDEO").unwrap();
    drop(temp_guard);
    assert!(!temp_vp.exists(), "RemoveOnDrop must clean up temp video");
    assert_eq!(
        std::fs::read(&existing_mp4).unwrap(),
        b"USER_ORIGINAL_VIDEO",
        "RemoveOnDrop must never delete pre-existing user .mp4"
    );

    let mut vid_item = super::api::RjItem {
        id: "1".into(),
        permlink: "v1".into(),
        kind: RjItemKind::Video,
        display_title: "Artist - Track".into(),
        author: "Artist".into(),
        duration_seconds: Some(5.0),
        thumbnail_url: None,
        canonical_url: "https://play.radiojavan.com/video/v1".into(),
        streams: vec![RjMediaStream {
            format_id: "hd".into(),
            label: "HD".into(),
            ext: "mp4".into(),
            url: format!("{base}/missing.mp4"),
            width: 1920,
            height: 1080,
            tbr_kbps: None,
            has_video: true,
            has_audio: true,
            is_hls: false,
        }],
        audio_meta: None,
        track_number: None,
        needs_full_meta: false,
    };
    let mut opts = sample_opts(None, None, Some("mp3"));
    opts.output_dir = out_dir.clone();
    opts.download_mode = Some("audio".into());
    let (tx, _rx) = mpsc::channel(16);
    assert!(dl
        .download_item(&mut vid_item, ItemOutput::single(&out_dir), &opts, tx)
        .await
        .is_err());
    assert_eq!(
        std::fs::read(&existing_mp4).unwrap(),
        b"USER_ORIGINAL_VIDEO",
        "extract_audio must never clobber or delete a pre-existing user .mp4"
    );
    // Also exercise full extract_audio_from_video -> find_tool("ffmpeg") path when LIBREGET_DATA_DIR
    // is configured (on Windows, unset LIBREGET_DATA_DIR hits a pre-existing dirs::data_dir() AV in tests).
    if !cfg!(windows) || std::env::var_os("LIBREGET_DATA_DIR").is_some() {
        vid_item.streams[0].url = format!("{base}/vid.mp4");
        let (tx_ext, _rx_ext) = mpsc::channel(16);
        assert!(dl
            .download_item(&mut vid_item, ItemOutput::single(&out_dir), &opts, tx_ext)
            .await
            .is_err());
        assert_eq!(
            std::fs::read(&existing_mp4).unwrap(),
            b"USER_ORIGINAL_VIDEO",
            "failed ffmpeg extraction must preserve pre-existing user .mp4"
        );
    }

    // 2. CURRENT_EMBED_PREFS metadata: false must skip enrich_audio_meta in download_items_into_dir.
    let item = super::api::RjItem {
        id: "1".into(),
        permlink: "song1".into(),
        kind: RjItemKind::Song,
        display_title: "A - S".into(),
        author: "A".into(),
        duration_seconds: Some(5.0),
        thumbnail_url: None,
        canonical_url: "https://play.radiojavan.com/song/song1".into(),
        streams: vec![RjMediaStream {
            format_id: "mp3-256".into(),
            label: "MP3 256".into(),
            ext: "mp3".into(),
            url: format!("{base}/audio.flac"),
            width: 0,
            height: 0,
            tbr_kbps: Some(256.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        }],
        audio_meta: Some(RjAudioMeta {
            title: "S".into(),
            artist: "A".into(),
            album: None,
            album_artist: None,
            track_number: None,
            track_total: None,
            year: None,
            comment: None,
            lyrics: None,
            source_url: None,
            cover_url: None,
        }),
        track_number: None,
        needs_full_meta: true,
    };
    let col = super::api::RjCollection {
        title: "Col".into(),
        author: "A".into(),
        thumbnail_url: None,
        items: vec![item],
        album_urls: Vec::new(),
        is_album: false,
    };
    let mut cache = CoverCache::new();
    let empty = HashSet::new();
    let mut no_meta_opts = sample_opts(None, None, None);
    no_meta_opts.output_dir = out_dir.clone();
    let (tx2, _rx2) = mpsc::channel(16);
    CURRENT_EMBED_PREFS
        .scope(
            EmbedPrefs {
                metadata: false,
                thumbnail: true,
            },
            dl.download_items_into_dir(col, &out_dir, &empty, &mut cache, &no_meta_opts, tx2),
        )
        .await
        .unwrap();
    assert_eq!(
        enrich_hits.load(Ordering::SeqCst),
        0,
        "enrich_audio_meta must not run when EmbedPrefs.metadata is false"
    );

    // 3. Cancellation in download() must bail instead of falling back to cached qualities.
    let cancel_opts = sample_opts(None, None, None);
    cancel_opts.cancel_token.cancel();
    let mut cancel_opts = cancel_opts;
    cancel_opts.output_dir = out_dir.clone();
    cancel_opts.page_url = Some("https://play.radiojavan.com/video/slow".into());
    let info = MediaInfo {
        title: "Fallback".into(),
        author: "A".into(),
        platform: "radiojavan".into(),
        duration_seconds: Some(1.0),
        thumbnail_url: None,
        available_qualities: vec![VideoQuality {
            label: "HD".into(),
            width: 1920,
            height: 1080,
            url: format!("{base}/audio.flac"),
            format: "mp4".into(),
        }],
        media_type: MediaType::Video,
        file_size_bytes: None,
    };
    let (tx3, _rx3) = mpsc::channel(8);
    let err = dl.download(&info, &cancel_opts, tx3).await.unwrap_err();
    assert!(
        err.to_string().contains("cancelled"),
        "expected cancelled error, got: {err}"
    );

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn platform_from_url_handles_radiojavan_trailing_dot_and_rejects_double_dot() {
    use crate::platforms::Platform;
    assert_eq!(
        Platform::from_url("https://play.radiojavan.com./song/ahllam-jorm"),
        Some(Platform::Other("radiojavan".to_string()))
    );
    assert_eq!(
        Platform::from_url("https://rj.app./m/zE1gnaal"),
        Some(Platform::Other("radiojavan".to_string()))
    );
    assert_eq!(
        Platform::from_url("https://play.radiojavan.com../song/ahllam-jorm"),
        None
    );
    assert_eq!(Platform::from_url("https://rj.app../m/zE1gnaal"), None);
}

#[tokio::test]
async fn remove_on_drop_cleans_part_and_cdn_403_and_cover_cancel() {
    // 1. RemoveOnDrop::with_part cleans both temp video and its `.part` sibling while preserving user .mp4.
    let out_dir = std::env::temp_dir().join(format!("libreget_rj_part_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).unwrap();
    let existing_mp4 = out_dir.join("User.mp4");
    std::fs::write(&existing_mp4, b"KEEP").unwrap();
    let final_mp3 = out_dir.join("User.mp3");
    let (temp_vp, guard) = plan_download_path(&out_dir, &final_mp3, true, "mp4");
    let mut part_os = temp_vp.as_os_str().to_owned();
    part_os.push(".part");
    let part_path = PathBuf::from(part_os);
    std::fs::write(&temp_vp, b"TMP").unwrap();
    std::fs::write(&part_path, b"PART").unwrap();
    drop(guard);
    assert!(!temp_vp.exists());
    assert!(!part_path.exists());
    assert_eq!(std::fs::read(&existing_mp4).unwrap(), b"KEEP");

    // 2. CDN HTTP 403 error classifies as blocked_source (not auth_required).
    let flac = synthetic_flac();
    let (base, _, _srv) = spawn_mock_server(move |path| {
        if path == "/cdn-403.mp3" {
            MockResponse::text("403 Forbidden", "text/plain", "denied")
        } else if path == "/audio.flac" {
            MockResponse::bytes("200 OK", "audio/flac", flac.clone())
        } else {
            MockResponse::text("404 Not Found", "text/plain", "missing")
        }
    })
    .await;
    let dl = RadioJavanDownloader::with_api_base(base.clone());
    let mut item_403 = super::api::RjItem {
        id: "1".into(),
        permlink: "s403".into(),
        kind: RjItemKind::Song,
        display_title: "A - 403".into(),
        author: "A".into(),
        duration_seconds: Some(1.0),
        thumbnail_url: None,
        canonical_url: "https://play.radiojavan.com/song/s403".into(),
        streams: vec![RjMediaStream {
            format_id: "mp3-320".into(),
            label: "MP3 320".into(),
            ext: "mp3".into(),
            url: format!("{base}/cdn-403.mp3"),
            width: 0,
            height: 0,
            tbr_kbps: Some(320.0),
            has_video: false,
            has_audio: true,
            is_hls: false,
        }],
        audio_meta: None,
        track_number: None,
        needs_full_meta: false,
    };
    let mut opts = sample_opts(None, None, None);
    opts.output_dir = out_dir.clone();
    let (tx, _rx) = mpsc::channel(8);
    let err_403 = dl
        .download_item(&mut item_403, ItemOutput::single(&out_dir), &opts, tx)
        .await
        .unwrap_err()
        .to_string();
    let (cat, hint) = crate::core::errors::classify_download_error(&err_403);
    assert_eq!(cat, "blocked_source", "unexpected error: {err_403}");
    assert!(!hint.to_ascii_lowercase().contains("browser extension"));

    // 3. Cancellation during slow cover fetch aborts promptly instead of stalling for COVER_TIMEOUT.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let slow_addr = listener.local_addr().unwrap();
    let _slow_srv = tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
    let mut item_cov = super::api::RjItem {
        id: "2".into(),
        permlink: "scov".into(),
        kind: RjItemKind::Song,
        display_title: "A - Cov".into(),
        author: "A".into(),
        duration_seconds: Some(1.0),
        thumbnail_url: Some(format!("http://{slow_addr}/cover.jpg")),
        canonical_url: "https://play.radiojavan.com/song/scov".into(),
        streams: vec![RjMediaStream {
            format_id: "flac".into(),
            label: "FLAC".into(),
            ext: "flac".into(),
            url: format!("{base}/audio.flac"),
            width: 0,
            height: 0,
            tbr_kbps: None,
            has_video: false,
            has_audio: true,
            is_hls: false,
        }],
        audio_meta: Some(RjAudioMeta {
            title: "Cov".into(),
            artist: "A".into(),
            album: None,
            album_artist: None,
            track_number: None,
            track_total: None,
            year: None,
            comment: None,
            lyrics: None,
            source_url: None,
            cover_url: Some(format!("http://{slow_addr}/cover.jpg")),
        }),
        track_number: None,
        needs_full_meta: false,
    };
    let mut cov_opts = sample_opts(None, None, None);
    cov_opts.output_dir = out_dir.clone();
    let cancel_tok = cov_opts.cancel_token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        cancel_tok.cancel();
    });
    let start = std::time::Instant::now();
    let (tx2, _rx2) = mpsc::channel(8);
    let cov_err = dl
        .download_item(&mut item_cov, ItemOutput::single(&out_dir), &cov_opts, tx2)
        .await
        .unwrap_err()
        .to_string();
    assert!(cov_err.contains("cancelled"), "got: {cov_err}");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "cover cancel stalled for {:?}",
        start.elapsed()
    );

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[tokio::test]
async fn real_ffmpeg_extract_audio_and_lofty_tagging_across_formats() {
    if cfg!(windows) && std::env::var_os("LIBREGET_DATA_DIR").is_none() {
        return;
    }
    let Some(ffmpeg_path) = crate::core::dependencies::find_tool("ffmpeg").await else {
        return;
    };

    let dir = std::env::temp_dir().join(format!("libreget_rj_ff_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let src_mp4 = dir.join("sample.mp4");
    let gen_status = crate::core::process::command(&ffmpeg_path)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:d=0.25",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.25",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&src_mp4)
        .status()
        .await
        .expect("ffmpeg generates synthetic mp4");
    assert!(gen_status.success(), "synthetic mp4 generation failed");

    let cancel = tokio_util::sync::CancellationToken::new();
    let meta = RjAudioMeta {
        title: "Tone".into(),
        artist: "Synth Artist".into(),
        album: Some("Test Suite".into()),
        album_artist: None,
        track_number: Some(1),
        track_total: Some(1),
        year: Some(2026),
        comment: None,
        lyrics: None,
        source_url: Some("https://play.radiojavan.com/video/tone".into()),
        cover_url: None,
    };
    let cover = (Arc::<[u8]>::from(fake_jpeg()), MimeType::Jpeg);

    for ext in ["mp3", "m4a", "flac", "opus", "ogg", "wav"] {
        let out_audio = dir.join(format!("out.{ext}"));
        let size = extract_audio_from_video(&src_mp4, &out_audio, ext, &cancel)
            .await
            .unwrap_or_else(|e| panic!("extract {ext} failed: {e}"));
        assert!(size > 0, "extracted {ext} must be non-empty");
        write_tags_atomic(&out_audio, &meta, Some(cover.clone()), Some(&cancel))
            .unwrap_or_else(|e| panic!("tagging {ext} failed: {e}"));
        let tagged = lofty::read_from_path(&out_audio)
            .unwrap_or_else(|e| panic!("reading tagged {ext} failed: {e}"));
        let tag = tagged
            .primary_tag()
            .unwrap_or_else(|| panic!("missing primary tag on {ext}"));
        assert_eq!(tag.title().as_deref(), Some("Tone"), "{ext} title");
        assert_eq!(
            tag.artist().as_deref(),
            Some("Synth Artist"),
            "{ext} artist"
        );
        assert_eq!(tag.pictures().len(), 1, "{ext} cover picture");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
