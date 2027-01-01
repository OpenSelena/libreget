import { describe, expect, it } from "vitest";
import {
  audioLanguage,
  downloadFormatArgs,
  groupAudioTracks,
  streamLabel,
  trackLabel,
  type FormatInfo,
} from "./audio-track";

function stream(id: string, overrides: Partial<FormatInfo> = {}): FormatInfo {
  return {
    format_id: id,
    ext: "webm",
    resolution: null,
    width: null,
    height: null,
    fps: null,
    vcodec: null,
    acodec: "opus",
    filesize: null,
    tbr: 128.6,
    has_video: false,
    has_audio: true,
    format_note: null,
    audio_language: "ja",
    ...overrides,
  };
}

describe("YouTube audio tracks", () => {
  it("keeps an original and its audio description separate even in the same language", () => {
    const tracks = groupAudioTracks([
      stream("251-0", { format_note: "Japanese original" }),
      stream("251-1", { audio_language: "ja-desc", format_note: "Japanese descriptive" }),
    ]);
    expect(tracks.map(track => track.streams[0].format_id)).toEqual(["251-0", "251-1"]);
    expect(trackLabel(tracks[0], "en", "Original")).toBe("Japanese · Original");
    expect(trackLabel(tracks[1], "en", "Original")).toContain("ja-desc");
    expect(trackLabel(tracks[1], "en", "Original")).toContain("Japanese descriptive");
    expect(audioLanguage("ja-desc", "ru")).toMatch(/японский/i);
    expect(audioLanguage("not_a_language", "en")).toBe("not_a_language");
  });

  it("distinguishes descriptions tagged only in the note", () => {
    const tracks = groupAudioTracks([
      stream("140-0"),
      stream("140-1", { format_note: "Japanese audio description" }),
    ]);
    expect(tracks.map(t => t.kind)).toEqual([null, "description"]);
  });

  it("prefers the highest bitrate without DRC and still offers every exact stream", () => {
    const formats = [
      stream("251-drc", { format_note: "DRC", tbr: 160 }),
      stream("140", { ext: "m4a", tbr: 96 }),
      stream("251"),
    ];
    const [track] = groupAudioTracks(formats);
    expect(track.streams.map(s => s.format_id)).toEqual(["251", "140", "251-drc"]);
    expect(streamLabel(track.streams[0])).toBe("#251 · WEBM · 129 kbps");
    expect(streamLabel(track.streams[2])).toContain("DRC");
    expect(formats[0].format_id).toBe("251-drc");
  });

  it("keeps untagged audio and excludes video, muxed streams and format expressions", () => {
    const tracks = groupAudioTracks([
      stream("140", { audio_language: null, tbr: null }),
      stream("18", { has_video: true }),
      stream("137", { has_video: true, has_audio: false }),
      stream("251/ba"),
    ]);
    expect(tracks).toHaveLength(1);
    expect(tracks[0].streams.map(s => streamLabel(s))).toEqual(["#140 · WEBM"]);
  });
});

describe("download_from_url format arguments", () => {
  const selection = {
    singleYouTube: true,
    mode: "auto",
    quality: "720p",
    formatId: null,
    audioStream: null,
    audioFormat: null,
  } as const;

  it("preserves the implicit selection, legacy formats and configured output by default", () => {
    expect(downloadFormatArgs(selection)).toEqual({ downloadMode: null, quality: "720p", formatId: null });
    expect(downloadFormatArgs({ ...selection, formatId: "18" }))
      .toEqual({ downloadMode: null, quality: "720p", formatId: "18" });
    expect(downloadFormatArgs({ ...selection, mode: "audio" }))
      .toEqual({ downloadMode: "audio", quality: "720p", formatId: null });
  });

  it.each([null, "137"])("pairs an exact track with the selected video (%s) or quality", formatId => {
    const audioStream = stream("251-0", { format_note: "Japanese original" });
    expect(downloadFormatArgs({ ...selection, formatId, audioStream, audioFormat: "mp3" }))
      .toEqual({
        downloadMode: null, quality: "720p", formatId,
        audioFormatId: "251-0", audioLanguage: "ja", audioTrackKind: "original",
      });
  });

  it.each(["mp3", "m4a"] as const)("extracts the selected audio alone as %s", audioFormat => {
    const audioStream = stream("140-1", { audio_language: "ja-desc" });
    expect(downloadFormatArgs({ ...selection, mode: "audio", formatId: "137", audioStream, audioFormat }))
      .toEqual({
        downloadMode: "audio", quality: "720p", formatId: null, audioFormat,
        audioFormatId: "140-1", audioLanguage: "ja-desc", audioTrackKind: "description",
      });
  });

  it("accepts independent source and output choices, including the Audio quality shortcut", () => {
    expect(downloadFormatArgs({ ...selection, quality: "audio", audioStream: stream("251-1") }))
      .toEqual({ downloadMode: "audio", quality: "best", formatId: null, audioFormatId: "251-1", audioLanguage: "ja" });
    expect(downloadFormatArgs({ ...selection, mode: "audio", audioFormat: "m4a" }))
      .toEqual({ downloadMode: "audio", quality: "720p", formatId: null, audioFormat: "m4a" });
  });

  it("preserves note-only description tags and untagged streams", () => {
    const described = stream("251-1", { format_note: "Japanese audio description" });
    expect(downloadFormatArgs({ ...selection, audioStream: described }))
      .toMatchObject({ audioFormatId: "251-1", audioLanguage: "ja", audioTrackKind: "description" });
    const untagged = stream("140", { audio_language: null });
    expect(downloadFormatArgs({ ...selection, audioStream: untagged }))
      .toEqual({ downloadMode: null, quality: "720p", formatId: null, audioFormatId: "140" });
  });

  it("ignores hidden audio choices when muted, downloading a playlist or using another platform", () => {
    const chosen = { ...selection, audioStream: stream("251-1"), audioFormat: "mp3" } as const;
    expect(downloadFormatArgs({ ...chosen, mode: "mute" }))
      .toEqual({ downloadMode: "mute", quality: "720p", formatId: null });
    expect(downloadFormatArgs({ ...chosen, singleYouTube: false, mode: "audio" }))
      .toEqual({ downloadMode: "audio", quality: "720p", formatId: null });
  });
});
