import { afterEach, describe, expect, it, vi } from "vitest";
import { invoke, transformCallback } from "@tauri-apps/api/core";
import { addFiles, clearFiles, getFiles, markFileComplete, markFileConverting } from "$lib/stores/convert-store.svelte";
import { installBridge, message } from "./bridge";
import { createEvents } from "./events";
import { request } from "./http";

vi.hoisted(() => { vi.stubGlobal("$state", <T>(value: T) => value); });
afterEach(() => {
  clearFiles();
  vi.unstubAllGlobals();
});

describe("browser transport", () => {
  it("returns Tauri's exact button labels to ask() and confirm()", () => {
    const confirm = vi.fn().mockReturnValueOnce(true).mockReturnValueOnce(false).mockReturnValueOnce(true);
    vi.stubGlobal("window", { confirm });
    expect(message("?", "YesNo")).toBe("Yes");
    expect(message("?", "OkCancel")).toBe("Cancel");
    expect(message("?", { OkCancelCustom: ["Start", "Stop"] })).toBe("Start");
  });

  it("forwards application commands and handles platform queries locally", async () => {
    const fetch = vi.fn().mockResolvedValue(Response.json({ result: { id: 7 } }));
    vi.stubGlobal("fetch", fetch);
    vi.stubGlobal("window", { addEventListener: vi.fn() });
    installBridge();
    expect(await invoke("plugin:app|version")).toBe(__APP_VERSION__);
    expect(await invoke("rpc_set_idle_stats")).toBeUndefined();
    expect(await invoke("sync_tray_labels")).toBeUndefined();
    expect(await invoke("get_settings", {})).toEqual({ id: 7 });
    expect(fetch).toHaveBeenCalledTimes(1);
    const [url, options] = fetch.mock.calls[0];
    expect(url).toBe("/api/invoke");
    expect(options.method).toBe("POST");
    expect(options.headers.get("X-LIBREGET")).toBe("1");
    expect(JSON.parse(options.body)).toEqual({ cmd: "get_settings", args: {} });
  });

  it("passes the uploaded torrent path through the home input", async () => {
    const path = "/tmp/libreget-imports/abc/sample.torrent";
    const fetch = vi.fn().mockResolvedValue(Response.json({ path }));
    const addEventListener = vi.fn();
    class Input {
      value = "";
      isConnected = true;
      hasAttribute = (name: string) => name === "data-web-torrent";
      dispatchEvent = vi.fn();
    }
    vi.stubGlobal("HTMLInputElement", Input);
    vi.stubGlobal("fetch", fetch);
    vi.stubGlobal("window", { addEventListener });
    installBridge();
    const drop = addEventListener.mock.calls.find(([name]) => name === "drop")![1];
    const target = new Input();
    await drop({
      target, dataTransfer: { files: [new File(["test"], "sample.torrent")] },
      preventDefault: vi.fn(), stopImmediatePropagation: vi.fn(),
    });
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(target.value).toBe(path);
    expect(target.dispatchEvent).toHaveBeenCalledWith(expect.objectContaining({ type: "input", bubbles: true }));
  });

  it("accepts file drags in an open Telegram chat and delivers the imported path", async () => {
    class Pane {
      isConnected = true;
      dataset = { webChat: "private:1" };
      closest(selector: string) { return selector === "[data-web-chat]" ? this : null; }
    }
    const path = "/tmp/libreget-imports/abc/notes.txt";
    const addEventListener = vi.fn();
    const listener = vi.fn();
    vi.stubGlobal("window", { addEventListener });
    vi.stubGlobal("Element", Pane);
    vi.stubGlobal("HTMLInputElement", class {});
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json({ path })));
    installBridge();
    const handler = transformCallback(listener);
    await invoke("plugin:event|listen", { event: "tauri://drag-drop", handler });
    const drag = {
      target: new Pane(), preventDefault: vi.fn(), stopImmediatePropagation: vi.fn(),
      dataTransfer: { types: ["Files"], files: [new File(["test"], "notes.txt")] },
    };
    const handlers = Object.fromEntries(addEventListener.mock.calls);
    handlers.dragover(drag);
    expect(drag.preventDefault).toHaveBeenCalledOnce();
    await handlers.drop(drag);
    expect(listener).toHaveBeenCalledWith(expect.objectContaining({
      payload: expect.objectContaining({ paths: [path] }),
    }));
  });

  it("preserves structured command errors", async () => {
    const error = { code: "busy" };
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(Response.json({ error })));
    await expect(request("/api/invoke", {})).rejects.toEqual(error);
  });

  it.each([
    { boot: "a", lostConversions: false, pending: "converting" },
    { boot: "a", lostConversions: true, pending: "error" },
    { boot: "b", lostConversions: false, pending: "error" },
  ])("settles replayed conversions before handling gaps ($boot, $lostConversions)", async ({ boot, lostConversions, pending }) => {
    let resume!: (reply: Response) => void;
    const poll = vi.fn()
      .mockResolvedValueOnce(Response.json({ boot: "a", cursor: 1, events: [] }))
      .mockReturnValueOnce(new Promise<Response>(resolve => { resume = resolve; }))
      .mockImplementation(() => new Promise(() => {}));
    vi.stubGlobal("fetch", (url: string) => url === "/api/events" ? poll() : Promise.resolve(Response.json({ result: 1 })));
    const events = createEvents();
    const queue = vi.fn();
    await events.listen("queue-state-update", events.transformCallback(queue));
    await events.listen("convert-complete", events.transformCallback(() => markFileComplete(1, "one.flac", 100)));
    addFiles(["one.wav", "two.wav"]);
    getFiles().forEach((file, index) => markFileConverting(file.id, index + 1));
    resume(Response.json({ boot, cursor: 500, lostConversions, events: [{ event: "convert-complete", payload: { id: 1 } }] }));
    await vi.waitFor(() => expect(poll).toHaveBeenCalledTimes(3));
    expect(getFiles().map(file => file.status)).toEqual(["complete", pending]);
    if (boot === "b") expect(queue).toHaveBeenCalledWith(expect.objectContaining({ payload: [] }));
  });

  it("shares subscriptions, restores them on restart and unregisters callbacks", async () => {
    const initial = { event: "queue-state-update", payload: [1] };
    const next = { event: "queue-state-update", payload: [2] };
    const fetch = vi.fn()
      .mockResolvedValueOnce(Response.json({ boot: "a", cursor: 1, events: [initial] }))
      .mockResolvedValueOnce(Response.json({ boot: "b", cursor: 2, events: [next] }))
      .mockResolvedValueOnce(Response.json({ result: 1 }))
      .mockResolvedValueOnce(Response.json({ result: 1 }))
      .mockImplementation(() => new Promise(() => {}));
    vi.stubGlobal("fetch", fetch);
    const events = createEvents();
    const first = vi.fn(), second = vi.fn();
    const [id] = await Promise.all([
      events.listen(initial.event, events.transformCallback(first)),
      events.listen(initial.event, events.transformCallback(second)),
    ]);
    await vi.waitFor(() => expect(second).toHaveBeenCalledTimes(2));
    expect(first).toHaveBeenCalledWith({ ...initial, id });
    expect(first).toHaveBeenCalledWith({ ...next, id });
    expect(fetch.mock.calls.filter(([url]) => url === "/api/invoke")).toHaveLength(2);
    events.unregister(id);
    events.deliver(next);
    expect(first).toHaveBeenCalledTimes(2);
    expect(second).toHaveBeenCalledTimes(3);
  });
});
