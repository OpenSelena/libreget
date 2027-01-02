import { afterEach, describe, expect, it, vi } from "vitest";
import { downloads, initialFolder, isDirectory, matchesFilter, mediaURL, openFileURL, openTab, upload } from "./files";

afterEach(() => vi.unstubAllGlobals());

describe("web file chooser", () => {
  it("uses the parent for a save suggestion and the directory for a folder chooser", () => {
    expect(initialFolder(downloads + "/clips/demo.webm", false)).toBe(downloads + "/clips");
    expect(initialFolder(downloads + "/clips", true)).toBe(downloads + "/clips");
    expect(initialFolder("/home/desktop", true)).toBe(downloads);
    expect(initialFolder("file.mp4", false)).toBe(downloads);
  });

  it("distinguishes dotted folders from files using the directory entries", async () => {
    vi.stubGlobal("fetch", async () => Response.json({ items: [
      { name: "course.v1", directory: true }, { name: "clip.mp4", directory: false },
    ] }));
    expect(await isDirectory(downloads + "/course.v1")).toBe(true);
    expect(await isDirectory(downloads + "/clip.mp4")).toBe(false);
  });

  it("matches complete extensions, including filters that accept any file", () => {
    expect(matchesFilter("clip.MP4", ["mp4"])).toBe(true);
    expect(matchesFilter("clip.mp4.txt", ["mp4"])).toBe(false);
    expect(matchesFilter("list.txt", ["*"])).toBe(true);
    expect(matchesFilter("list.txt", [])).toBe(true);
  });

  it("uses the current port and preserves the exact file name in media URLs", () => {
    vi.stubGlobal("location", { origin: "http://127.0.0.1:12345" });
    for (const path of [downloads + "/a #01 + 2.mp4", "/tmp/libreget-imports/abc/試験.webm"]) {
      const url = new URL(mediaURL(path));
      expect(url.origin).toBe(location.origin);
      expect(url.pathname).toBe("/files/media");
      expect(url.searchParams.get("path")).toBe(path);
    }
    expect(mediaURL(downloads + "-backup/clip.mp4")).toBe("");
    expect(mediaURL(downloads + "/../clip.mp4")).toBe("");
  });

  it("routes explicit opens separately from embedded previews", () => {
    vi.stubGlobal("location", { origin: "http://127.0.0.1:12345" });
    for (const name of ["guide #1.pdf", "文章 + docs.zip", "clip.mp4"]) {
      const path = downloads + "/" + name;
      const url = new URL(openFileURL(path));
      expect(url.origin).toBe(location.origin);
      expect(url.pathname).toBe("/files/open");
      expect(url.searchParams.get("path")).toBe(path);
      expect(new URL(mediaURL(path)).pathname).toBe("/files/media");
    }
    expect(openFileURL(downloads + "/../guide.pdf")).toBe("");
    expect(openFileURL(downloads + "-backup/guide.pdf")).toBe("");
  });

  it("only opens web links in a separate tab", () => {
    const open = vi.fn();
    vi.stubGlobal("window", { open });
    openTab("https://example.org/");
    expect(open).toHaveBeenCalledWith("https://example.org/", "_blank", "noopener,noreferrer");
    expect(() => openTab("file:///example")).toThrow();
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("checks all import sizes before copying the first file", async () => {
    const fetch = vi.fn();
    vi.stubGlobal("fetch", fetch);
    await expect(upload([{ size: 12 }, { size: 256 * 1024 ** 2 + 1 }] as File[])).rejects.toBeTruthy();
    expect(fetch).not.toHaveBeenCalled();
  });
});
