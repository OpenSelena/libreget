import { get } from "svelte/store";
import { t } from "$lib/i18n";
import { getFiles, markFileError } from "$lib/stores/convert-store.svelte";
import { request } from "./http";

type Message = { event: string; payload: unknown };
type Batch = { boot: string; cursor: number; events: Message[]; lostConversions?: boolean };
type Callback = (value: unknown) => void;

// One long poll per tab. The relay shares a Tauri subscription between tabs
// and includes its current queue in the first poll after each restart.
export function createEvents() {
  let nextId = 1;
  let firstPoll: Promise<void> | undefined;
  const callbacks = new Map<number, { fn: Callback; once: boolean }>();
  const listeners = new Map<number, string>();
  const subscriptions = new Map<string, Promise<void>>();
  let queue: Message | undefined;

  function transformCallback(fn: Callback, once = false) {
    const id = nextId++;
    callbacks.set(id, { fn, once });
    return id;
  }

  function runCallback(id: number, value: unknown) {
    const callback = callbacks.get(id);
    if (!callback) return;
    if (callback.once) callbacks.delete(id);
    callback.fn(value);
  }

  function deliver(message: Message) {
    if (message.event === "queue-state-update") queue = message;
    for (const [id, event] of listeners) {
      if (event !== message.event) continue;
      try {
        runCallback(id, { ...message, id });
      } catch (error) {
        console.error("LibreGet event", event, error);
      }
    }
  }

  function subscribe(event: string) {
    const pending = subscriptions.get(event);
    if (pending) return pending;
    const job = request("/api/invoke", { cmd: "subscribe", args: { event } })
      .then(() => {})
      .catch(error => {
        subscriptions.delete(event);
        throw error;
      });
    subscriptions.set(event, job);
    return job;
  }

  async function poll(ready: () => void) {
    let boot: string | null = null;
    let cursor: number | null = null;
    for (;;) {
      try {
        const batch: Batch = await request("/api/events", { boot, cursor });
        const restarted = boot !== null && boot !== batch.boot;
        if (restarted) {
          queue = undefined;
          subscriptions.clear();
          const names = new Set(listeners.values());
          await Promise.all([...names].filter(name => !name.startsWith("tauri://")).map(subscribe));
        }
        for (const message of batch.events) deliver(message);
        if (restarted && !queue) deliver({ event: "queue-state-update", payload: [] });
        if (restarted || (boot !== null && batch.lostConversions)) {
          // Replayed completions have already settled their files. Release
          // batch waiters whose results can no longer be recovered.
          for (const file of getFiles()) {
            if (file.status === "converting" && file.conversionId !== undefined) {
              markFileError(file.conversionId, get(t)("web.disconnected"));
            }
          }
        }
        boot = batch.boot;
        cursor = batch.cursor;
        ready();
      } catch {
        await new Promise(resolve => setTimeout(resolve, 1200));
      }
    }
  }

  function unregister(id: number) {
    callbacks.delete(id);
    listeners.delete(id);
  }

  async function listen(event: string, handler: number) {
    // The local callback ID doubles as Tauri's per-tab listener ID.
    if (!event.startsWith("tauri://")) {
      firstPoll ??= new Promise<void>(resolve => void poll(resolve));
      await firstPoll;
      listeners.set(handler, event);
      try {
        if (event === queue?.event) runCallback(handler, { ...queue, id: handler });
        await subscribe(event);
      } catch (error) {
        unregister(handler);
        throw error;
      }
    } else {
      listeners.set(handler, event);
    }
    return handler;
  }

  return { transformCallback, runCallback, deliver, listen, unregister };
}
