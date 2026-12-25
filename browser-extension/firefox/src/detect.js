const MEDIA_CONTENT_TYPES = new Set([
  "audio",
  "clip",
  "course",
  "image",
  "playlist",
  "post",
  "profile",
  "reel",
  "short",
  "video",
]);

export function detectSupportedMediaUrl(rawUrl) {
  if (!rawUrl || typeof rawUrl !== "string") {
    return null;
  }

  if (!(rawUrl.startsWith("http://") || rawUrl.startsWith("https://"))) {
    return null;
  }

  let parsed;
  try {
    parsed = new URL(rawUrl);
  } catch {
    return null;
  }

  const platform = detectPlatform(parsed);
  if (!platform) {
    return null;
  }

  const contentType = detectContentType(platform, parsed);
  return {
    platform,
    contentType,
    supported: MEDIA_CONTENT_TYPES.has(contentType),
    url: rawUrl,
  };
}

function detectPlatform(url) {
  const host = url.hostname.toLowerCase().replace(/\.$/, "");

  if (matchesHost(host, "hotmart.com")) return "hotmart";
  if (matchesHost(host, "youtube.com") || matchesHost(host, "youtube-nocookie.com") || host === "youtu.be") return "youtube";
  if (matchesHost(host, "instagram.com") || matchesHost(host, "ddinstagram.com")) return "instagram";
  if (matchesHost(host, "tiktok.com")) return "tiktok";
  if (matchesHost(host, "twitter.com") || matchesHost(host, "x.com") || matchesHost(host, "vxtwitter.com") || matchesHost(host, "fixvx.com")) return "twitter";
  if (matchesHost(host, "reddit.com") || host === "v.redd.it" || host === "redd.it") return "reddit";
  if (matchesHost(host, "twitch.tv")) return "twitch";
  if (host === "pin.it" || isPinterestHost(host)) return "pinterest";
  if (host === "bsky.app" || host.endsWith(".bsky.app")) return "bluesky";
  if (host === "t.me" || matchesHost(host, "telegram.me") || matchesHost(host, "telegram.org")) return "telegram";
  if (matchesHost(host, "vimeo.com")) return "vimeo";
  if (matchesHost(host, "udemy.com")) return "udemy";
  if (matchesHost(host, "bilibili.com") || host === "b23.tv") return "bilibili";
  if (matchesHost(host, "radiojavan.com") || matchesHost(host, "rj.app")) return "radiojavan";
  if (host === "docs.google.com") return "gdocs";

  return null;
}

function detectContentType(platform, url) {
  const segments = url.pathname.split("/").filter(Boolean);
  switch (platform) {
    case "youtube":
      return parseYouTube(url, segments);
    case "instagram":
      return parseInstagram(segments);
    case "tiktok":
      return parseTikTok(segments);
    case "twitter":
      return parseTwitter(segments);
    case "reddit":
      return parseReddit(url, segments);
    case "twitch":
      return parseTwitch(url, segments);
    case "hotmart":
      return parseHotmart(segments);
    case "pinterest":
      return parsePinterest(segments);
    case "bluesky":
      return parseBluesky(segments);
    case "telegram":
      return parseTelegram(segments);
    case "vimeo":
      return parseVimeo(segments);
    case "udemy":
      return parseUdemy(segments);
    case "bilibili":
      return parseBilibili(segments);
    case "radiojavan":
      return parseRadioJavan(url, segments);
    case "gdocs":
      return parseGdocs(segments);
    default:
      return "unknown";
  }
}

function parseYouTube(url, segments) {
  const hasVideo = url.searchParams.get("v");
  if (hasVideo) {
    return url.searchParams.has("list") ? "playlist" : "video";
  }

  if (url.hostname.toLowerCase() === "youtu.be" && segments[0]) {
    return "video";
  }

  if (segments[0] === "shorts" && segments[1]) {
    return "short";
  }

  if (segments[0] === "playlist" && url.searchParams.get("list")) {
    return "playlist";
  }

  if ((segments[0] === "live" || segments[0] === "embed" || segments[0] === "v") && segments[1]) {
    return "video";
  }

  if (
    segments[0] === "channel" ||
    segments[0] === "c" ||
    (segments[0] && segments[0].startsWith("@"))
  ) {
    return "profile";
  }

  return "unknown";
}

function parseInstagram(segments) {
  switch (segments[0]) {
    case "p":
      return segments[1] ? "post" : "unknown";
    case "reel":
    case "reels":
      return segments[1] ? "reel" : "unknown";
    case "stories":
      return segments[2] ? "image" : "unknown";
    default:
      return segments[0] && !["explore", "accounts", "direct"].includes(segments[0]) ? "profile" : "unknown";
  }
}

function parseTikTok(segments) {
  if (segments[0]?.startsWith("@")) {
    if (segments[1] === "video" && segments[2]) {
      return "video";
    }
    return "profile";
  }

  // Short video links (/t/<code>) and embeds (/embed/v2/<id>)
  if (segments[0] === "t" && segments[1]) {
    return "video";
  }
  if (segments[0] === "embed" && segments[1] === "v2" && segments[2]) {
    return "video";
  }

  return "unknown";
}

function parseTwitter(segments) {
  if (segments.length >= 3 && segments[1] === "status" && segments[2]) {
    return "post";
  }

  return segments[0] && !["search", "explore", "settings", "i"].includes(segments[0]) ? "profile" : "unknown";
}

function parseReddit(url, segments) {
  const host = url.hostname.toLowerCase();

  if (host === "v.redd.it" || host === "redd.it") {
    return segments[0] ? "video" : "unknown";
  }

  if (segments.length >= 4 && segments[0] === "r" && segments[2] === "comments" && segments[3]) {
    return "post";
  }

  if (segments[0] === "comments" && segments[1]) {
    return "post";
  }

  if (segments[0] === "video" && segments[1]) {
    return "video";
  }

  if (segments[0] === "r") {
    if (segments.length >= 4 && segments[2] === "s" && segments[3]) {
      return "post";
    }
    return segments[1] ? "profile" : "unknown";
  }

  return "unknown";
}

function parseTwitch(url, segments) {
  const host = url.hostname.toLowerCase();

  if (segments[0] === "videos" && segments[1]) {
    return "video";
  }

  if (host.includes("clips.twitch.tv") && segments[0]) {
    return "clip";
  }

  if (segments.length >= 3 && segments[1] === "clip" && segments[2]) {
    return "clip";
  }

  const twitchNonChannel = ["directory", "settings", "downloads", "jobs", "turbo", "store", "inventory", "wallet", "subscriptions", "friends", "prime"];
  if (segments[0] && !twitchNonChannel.includes(segments[0])) {
    return "video"; // live stream — downloadable via yt-dlp
  }

  return "unknown";
}

function parseHotmart(segments) {
  return segments.some((segment) => ["club", "lesson", "course"].includes(segment)) ? "course" : "unknown";
}

function parsePinterest(segments) {
  if (segments[0] === "pin" && segments[1]) {
    return "image";
  }

  return "unknown";
}

function parseBluesky(segments) {
  if (segments.length >= 4 && segments[0] === "profile" && segments[2] === "post" && segments[3]) {
    return "post";
  }

  if (segments[0] === "profile" && segments[1]) {
    return "profile";
  }

  return "unknown";
}

function parseTelegram(segments) {
  if (segments.length >= 2 && /^\d+$/.test(segments[1])) {
    return "post";
  }

  return segments[0] && !["joinchat", "addstickers", "login", "share"].includes(segments[0]) ? "profile" : "unknown";
}

function parseVimeo(segments) {
  return segments[0] && /^\d+$/.test(segments[0]) ? "video" : "unknown";
}

function parseUdemy(segments) {
  return segments[0] === "course" && segments[1] ? "course" : "unknown";
}

function parseBilibili(segments) {
  return segments[0] === "video" && segments[1] ? "video" : "unknown";
}

function decodeRjSegment(segment, isArtist = false) {
  if (!segment) return null;
  const raw = isArtist ? segment.replaceAll("+", " ") : segment;
  let decoded = raw;
  try {
    decoded = decodeURIComponent(raw);
  } catch {
    return null;
  }
  const trimmed = decoded.trim();
  if (!trimmed || /[\u0000-\u001f\u007f-\u009f]/.test(trimmed)) return null;
  return trimmed;
}

function hasRjSegment(segment, isArtist = false) {
  return decodeRjSegment(segment, isArtist) !== null;
}

function parseRadioJavan(url, segments) {
  if (segments.length === 0) return "unknown";

  const s0 = decodeRjSegment(segments[0])?.toLowerCase();
  if (!s0) return "unknown";
  const host = url.hostname.toLowerCase().replace(/\.$/, "");
  const isShort = matchesHost(host, "rj.app");

  if (isShort || ["m", "p", "v", "pm", "pv", "ma", "a", "ps"].includes(s0)) {
    if (!hasRjSegment(segments[1])) return "unknown";
    if (s0 === "m" || s0 === "p") return "audio";
    if (s0 === "v") return "video";
    if (s0 === "a") return "profile";
    if (["pm", "pv", "ma", "ps"].includes(s0)) return "playlist";
    return "unknown";
  }

  switch (s0) {
    case "song":
    case "mp3":
      return hasRjSegment(segments[1]) ? "audio" : "unknown";
    case "podcast": {
      const s1 = decodeRjSegment(segments[1])?.toLowerCase();
      if (!s1) return "unknown";
      if (s1 === "show") {
        return hasRjSegment(segments[2]) ? "playlist" : "unknown";
      }
      return "audio";
    }
    case "video":
      return hasRjSegment(segments[1]) ? "video" : "unknown";
    case "album":
      return hasRjSegment(segments[1]) ? "playlist" : "unknown";
    case "artist":
    case "artists":
      if (!hasRjSegment(segments[1], true)) return "unknown";
      if (segments[2] !== undefined && !hasRjSegment(segments[2])) return "unknown";
      return "profile";
    case "playlist":
      return parseRadioJavanPlaylist(segments.slice(1));
    case "mp3s": {
      const s1 = decodeRjSegment(segments[1])?.toLowerCase();
      if (s1 === "mp3") return hasRjSegment(segments[2]) ? "audio" : "unknown";
      if (s1 === "album") return hasRjSegment(segments[2]) ? "playlist" : "unknown";
      return "unknown";
    }
    case "podcasts": {
      const s1 = decodeRjSegment(segments[1])?.toLowerCase();
      if (s1 === "show") return hasRjSegment(segments[2]) ? "playlist" : "unknown";
      if (s1 === "podcast") {
        const s2 = decodeRjSegment(segments[2])?.toLowerCase();
        if (!s2) return "unknown";
        if (s2 === "show") {
          return hasRjSegment(segments[3]) ? "playlist" : "unknown";
        }
        return "audio";
      }
      return "unknown";
    }
    case "videos":
      return decodeRjSegment(segments[1])?.toLowerCase() === "video" && hasRjSegment(segments[2])
        ? "video"
        : "unknown";
    case "playlists":
      return decodeRjSegment(segments[1])?.toLowerCase() === "playlist"
        ? parseRadioJavanPlaylist(segments.slice(2))
        : "unknown";
    default:
      return "unknown";
  }
}

function parseRadioJavanPlaylist(rest) {
  const first = decodeRjSegment(rest[0])?.toLowerCase();
  if (!first) return "unknown";
  if (["mp3", "mp3s", "video", "videos"].includes(first)) {
    return hasRjSegment(rest[1]) ? "playlist" : "unknown";
  }
  if (first === "podcast" || first === "podcasts") {
    return "unknown";
  }
  return "playlist";
}

function parseGdocs(segments) {
  if (
    (segments[0] === "presentation" || segments[0] === "document" || segments[0] === "spreadsheets") &&
    segments[1] === "d" &&
    segments[2]
  ) {
    if (segments[2] === "e") {
      return segments[3] ? "post" : "unknown";
    }
    return "post";
  }
  return "unknown";
}

function matchesHost(host, domain) {
  return host === domain || host.endsWith(`.${domain}`);
}

function isPinterestHost(host) {
  return /(?:^|\.)pinterest\.\w+(?:\.\w+)?$/.test(host);
}
