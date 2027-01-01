use anyhow::{anyhow, ensure, Context, Result};
use libreget_core::core::tools::instagram::{
    media::MediaItem, profile, IgClient, IgError, Session,
};
use libreget_core::models::media::{MediaInfo, MediaType, VideoQuality};

/// Reuse the desktop Instagram tools with the account imported by the CLI.
/// A feed or a missing Story must never fall back to a video playlist.
pub(super) async fn resolve_story(username: &str, id: &str) -> Result<(MediaInfo, String)> {
    let path = crate::reporter::default_cookie_path()
        .context("Instagram Stories require a signed-in account (libreget-cli import-cookies)")?;
    let contents = tokio::fs::read_to_string(path)
        .await
        .context("Cannot read the default cookie file")?;
    let session = Session::from_netscape(&contents)
        .context("The default account needs a valid Instagram session")?;
    let client = IgClient::new(session)?;
    story_by_username(
        username,
        id,
        async |name| profile::resolve_username(&client, name).await,
        async |pk| profile::stories_of(&client, pk).await,
    )
    .await
}

async fn story_by_username(
    username: &str,
    id: &str,
    lookup: impl AsyncFnOnce(&str) -> Result<profile::UserInfo, IgError>,
    stories: impl AsyncFnOnce(&str) -> Result<Vec<MediaItem>, IgError>,
) -> Result<(MediaInfo, String)> {
    let user = lookup(username).await?;
    ensure!(
        !user.pk.is_empty() && user.username.eq_ignore_ascii_case(username),
        "Instagram returned a different account"
    );
    let items = stories(&user.pk).await?;
    select_story(items, username, id)
}

fn select_story(items: Vec<MediaItem>, username: &str, id: &str) -> Result<(MediaInfo, String)> {
    let mut matching = items.into_iter().filter(|item| item.pk == id);
    let item = matching
        .next()
        .ok_or_else(|| anyhow!("Instagram Story {id} is unavailable or expired"))?;
    ensure!(
        matching.next().is_none()
            && item.username.eq_ignore_ascii_case(username)
            && item.files.len() == 1,
        "Cannot verify a single Instagram Story for {username}/{id}"
    );
    if let Some(expiry) = item.expiring_at {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        ensure!(
            expiry > now.as_secs() as i64,
            "Instagram Story {id} expired"
        );
    }
    let file = &item.files[0];
    ensure!(file.pk == id, "Instagram returned a different Story file");
    let (media_type, format) = match (item.media_type, file.kind.as_str()) {
        (1, "image") => (MediaType::Photo, "jpg"),
        (2, "video") => (MediaType::Video, "mp4"),
        _ => anyhow::bail!("Missing original media for Instagram Story {id}"),
    };
    let info = MediaInfo {
        title: format!("story_{id}"),
        author: item.username,
        platform: "instagram".into(),
        duration_seconds: (item.duration > 0.0).then_some(item.duration),
        thumbnail_url: Some(item.thumbnail),
        available_qualities: vec![VideoQuality {
            label: "original".into(),
            width: file.width as u32,
            height: file.height as u32,
            url: file.url.clone(),
            format: format.into(),
        }],
        media_type,
        file_size_bytes: None,
    };
    Ok((info, item.pk))
}

#[cfg(test)]
mod tests {
    use super::*;
    use libreget_core::core::tools::instagram::media::parse_item;
    use serde_json::json;

    const ID: &str = "3811480328699137079";

    fn story(id: &str, video: bool) -> MediaItem {
        let mut data = json!({
            "pk": id, "media_type": 1, "product_type": "story",
            "user": {"username": "Alice"},
            "image_versions2": {"candidates": [
                {"url": format!("https://example.org/{id}.jpg"), "width": 720, "height": 1280}
            ]}
        });
        if video {
            data["media_type"] = json!(2);
            data["video_versions"] = json!([{"url": "https://example.org/story.mp4"}]);
        }
        parse_item(&data).unwrap()
    }

    #[tokio::test]
    async fn numeric_username_uses_the_verified_account_id() {
        let lookup = async |name: &str| {
            assert_eq!(name, "00123");
            Ok(profile::UserInfo {
                username: name.to_owned(),
                pk: "456".into(),
                ..Default::default()
            })
        };
        let (info, id) = story_by_username("00123", ID, lookup, async |pk| {
            assert_eq!(pk, "456");
            let mut item = story(ID, false);
            item.username = "00123".into();
            Ok(vec![item])
        })
        .await
        .unwrap();
        assert_eq!(info.author, "00123");
        assert_eq!(id, ID);

        for (name, pk) in [("other", "456"), ("00123", "")] {
            let result = story_by_username(
                "00123",
                ID,
                async |_| {
                    Ok(profile::UserInfo {
                        username: name.into(),
                        pk: pk.into(),
                        ..Default::default()
                    })
                },
                async |_| panic!("unexpected fetch for an unverified account"),
            )
            .await;
            assert!(result.is_err());
        }
    }

    #[test]
    fn exact_id_selects_one_photo_even_among_nearby_video_ids() {
        let items = vec![
            story("3811480328699137078", true),
            story(ID, false),
            story("3811480328699137080", true),
        ];
        let (info, id) = select_story(items, "alice", ID).unwrap();
        assert_eq!(id, ID);
        assert_eq!(info.media_type, MediaType::Photo);
        assert_eq!(info.available_qualities.len(), 1);
        assert_eq!(
            info.available_qualities[0].url,
            format!("https://example.org/{ID}.jpg")
        );
    }

    #[test]
    fn video_uses_original_and_never_its_poster() {
        let (info, _) = select_story(vec![story(ID, true)], "alice", ID).unwrap();
        assert_eq!(info.media_type, MediaType::Video);
        assert_eq!(
            info.available_qualities[0].url,
            "https://example.org/story.mp4"
        );
        let mut poster = story(ID, false);
        poster.media_type = 2;
        assert!(select_story(vec![poster], "alice", ID).is_err());
    }

    #[test]
    fn rejects_missing_duplicate_expired_or_inconsistent_stories() {
        let item = story(ID, false);
        let mut expired = item.clone();
        expired.expiring_at = Some(1);
        let mut wrong_file = item.clone();
        wrong_file.files[0].pk = "7".into();
        let mut multiple = item.clone();
        multiple.files.push(item.files[0].clone());
        for feed in [
            vec![],
            vec![story("7", true)],
            vec![item.clone(), item.clone()],
            vec![expired],
            vec![wrong_file],
            vec![multiple],
        ] {
            assert!(select_story(feed, "alice", ID).is_err());
        }
        assert!(select_story(vec![item], "bob", ID).is_err());
    }
}
