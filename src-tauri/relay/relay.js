// Only this bundled webview has access to Tauri IPC. The server validates
// browser commands before putting them on the private socket.
(() => {
  "use strict";
  const { invoke, transformCallback, unregisterCallback } = window.__TAURI_INTERNALS__;
  const subscriptions = new Map();
  let queueReceived = false;
  const send = data => invoke("send_browser_message", { packet: JSON.stringify(data) });
  const shutdown = () => invoke("force_exit_app");

  // The HTTP server fans out one Tauri event stream to all browser tabs.
  function subscribe(event) {
    if (!subscriptions.has(event)) {
      const handler = transformCallback(({ payload }) => {
        if (event === "queue-state-update") queueReceived = true;
        void send({ event, payload }).catch(shutdown);
      });
      const job = invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler });
      subscriptions.set(event, job);
      job.catch(() => {
        subscriptions.delete(event);
        unregisterCallback(handler);
      });
    }
    return subscriptions.get(event);
  }

  async function dispatch({ id, cmd, args }) {
    if (cmd === "receive_browser_call" || cmd === "send_browser_message" || cmd === "browser_queue_snapshot") {
      return send({ id, error: "denied" });
    }
    try {
      const result = cmd === "subscribe" ? await subscribe(args.event) : await invoke(cmd, args);
      return send({ id, result: result ?? null });
    } catch (reason) {
      return send({ id, error: reason instanceof Error ? reason.message : reason ?? "LibreGet" });
    }
  }

  async function run() {
    await subscribe("queue-state-update");
    // History hydration may have finished before the WebKit page loaded.
    // Prefer a live update if one arrived while taking the initial snapshot.
    const snapshot = await invoke("browser_queue_snapshot");
    if (!queueReceived) await send({ event: "queue-state-update", payload: snapshot });
    await send({ ready: true });
    for (;;) {
      const line = await invoke("receive_browser_call");
      // Downloads and conversions must not block other requests or events.
      void dispatch(JSON.parse(line)).catch(shutdown);
    }
  }

  // A disconnected relay cannot service browser calls. Let the container
  // supervisor restart both sides together.
  void run().catch(shutdown);
})();
