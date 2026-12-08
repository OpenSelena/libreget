import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

type NamiStore = typeof import("./nami_download_store.svelte");

let store: NamiStore;

beforeAll(async () => {
  vi.stubGlobal("$state", <T>(value: T) => value);
  store = await import("./nami_download_store.svelte");
});

afterAll(() => {
  vi.unstubAllGlobals();
});

describe("nami_download_store", () => {
  it("updates draft properties via setDraft without resetting others", () => {
    store.setDraft({
      url: "https://instagram.com/test",
      contentType: "photos",
      since: "7d",
      limit: 50,
      resume: false,
      writeMetadata: true,
    });
    expect(store.getDraft().url).toBe("https://instagram.com/test");
    expect(store.getDraft().contentType).toBe("photos");
    expect(store.getDraft().since).toBe("7d");
    expect(store.getDraft().limit).toBe(50);
    expect(store.getDraft().resume).toBe(false);
    expect(store.getDraft().writeMetadata).toBe(true);

    store.setDraft({ selectedProfileUrl: "https://instagram.com/selected" });
    expect(store.getDraft().url).toBe("https://instagram.com/test");
    expect(store.getDraft().selectedProfileUrl).toBe("https://instagram.com/selected");
    expect(store.getDraft().since).toBe("7d");
  });

  it("handles empty draft resets cleanly", () => {
    store.setDraft({ url: "", selectedProfileUrl: null });
    expect(store.getDraft().url).toBe("");
    expect(store.getDraft().selectedProfileUrl).toBeNull();
  });
});
