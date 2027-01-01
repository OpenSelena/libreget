export type FormatInfo = {
  format_id: string;
  ext: string;
  resolution: string | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  vcodec: string | null;
  acodec: string | null;
  filesize: number | null;
  filesize_is_estimate?: boolean;
  tbr: number | null;
  has_video: boolean;
  has_audio: boolean;
  format_note: string | null;
  audio_language: string | null;
};

export type AudioOutput = "mp3" | "m4a" | null;
type DownloadMode = "auto" | "audio" | "mute";

type AudioTrack = {
  language: string | null;
  kind: "original" | "description" | null;
  streams: FormatInfo[];
};

export function isAudioStream(format: FormatInfo): boolean {
  return format.has_audio && !format.has_video && /^[0-9][A-Za-z0-9_.-]{0,63}$/.test(format.format_id);
}

function trackKind(format: FormatInfo): AudioTrack["kind"] {
  const code = format.audio_language ?? "";
  const note = format.format_note ?? "";
  if (/-desc$/i.test(code) || /\b(descriptive|audio description)\b/i.test(note)) return "description";
  if (/-orig$/i.test(code) || /\boriginal\b/i.test(note)) return "original";
  return null;
}

export function groupAudioTracks(formats: FormatInfo[]): AudioTrack[] {
  const tracks: AudioTrack[] = [];
  for (const stream of formats.filter(isAudioStream)) {
    const language = stream.audio_language;
    const kind = trackKind(stream);
    const track = tracks.find(t => t.language === language && t.kind === kind);
    if (track) track.streams.push(stream);
    else tracks.push({ language, kind, streams: [stream] });
  }
  // The first stream is selected when the user chooses a language.
  // Prefer uncompressed dynamics, then the highest available bitrate.
  const drc = (stream: FormatInfo) => Number(/\bDRC\b/i.test(stream.format_note ?? ""));
  for (const track of tracks) {
    track.streams.sort((a, b) => drc(a) - drc(b) || (b.tbr ?? 0) - (a.tbr ?? 0));
  }
  return tracks.sort((a, b) => (a.language ?? "").localeCompare(b.language ?? ""));
}

export function audioLanguage(code: string | null, locale: string): string {
  if (!code) return "";
  // yt-dlp suffixes distinguish tracks but are not part of the language tag.
  const language = code.replace(/-(desc|orig)$/i, "");
  try {
    return new Intl.DisplayNames(locale, { type: "language" }).of(language) || language;
  } catch {
    return language;
  }
}

export function trackLabel(track: AudioTrack, locale: string, original: string): string {
  const name = audioLanguage(track.language, locale);
  const first = track.streams[0];
  if (!name) return first.format_note || `#${first.format_id}`;
  if (track.kind === "original") return `${name} · ${original}`;
  if (track.kind === "description") {
    return [name, track.language, first.format_note].filter(Boolean).join(" · ");
  }
  return name;
}

export function streamLabel(stream: FormatInfo, grouped = false): string {
  const note = stream.format_note ?? "";
  return [
    `#${stream.format_id}`,
    stream.ext.toUpperCase(),
    stream.tbr ? `${Math.round(stream.tbr)} kbps` : "",
    grouped ? note.match(/\bDRC\b/i)?.[0] : note,
  ].filter(Boolean).join(" · ");
}

export function audioOnly(mode: DownloadMode, quality: string): boolean {
  return mode === "audio" || (mode === "auto" && quality === "audio");
}

type FormatSelection = {
  singleYouTube: boolean;
  mode: DownloadMode;
  quality: string;
  formatId: string | null;
  audioStream: FormatInfo | null;
  audioFormat: AudioOutput;
};

export function downloadFormatArgs(selection: FormatSelection) {
  const { singleYouTube, mode, quality, formatId, audioStream, audioFormat } = selection;
  const defaults = { downloadMode: mode === "auto" ? null : mode, quality, formatId };
  if (!singleYouTube || mode === "mute") return defaults;
  const kind = audioStream && trackKind(audioStream);
  const track = audioStream && {
    audioFormatId: audioStream.format_id,
    ...(audioStream.audio_language && { audioLanguage: audioStream.audio_language }),
    ...(kind && { audioTrackKind: kind }),
  };
  if (!audioOnly(mode, quality)) return { ...defaults, ...track };
  if (!track && !audioFormat) return defaults;
  return {
    downloadMode: "audio",
    quality: quality === "audio" ? "best" : quality,
    formatId: null,
    ...track,
    ...(audioFormat && { audioFormat }),
  };
}
