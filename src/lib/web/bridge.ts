import { request } from "./http";
import { createEvents } from "./events";
import { downloads, isDirectory, mediaURL, openFileURL, openTab, pick, upload, type PickerOptions } from "./files";

type Buttons = string | { OkCancelCustom?: string[]; OkCustom?: string };
type Args = {
  event?: string;
  eventId?: number;
  handler?: number;
  path?: string;
  paths?: string[];
  url?: string;
  message?: string;
  buttons?: Buttons;
  options?: PickerOptions;
  directory?: number;
  text?: string;
  value?: string;
};

// plugin-dialog's confirm() and ask() compare the returned button label.
export function message(text: string, buttons?: Buttons) {
  if (buttons === "YesNo") return window.confirm(text) ? "Yes" : "No";
  if (buttons === "OkCancel") return window.confirm(text) ? "Ok" : "Cancel";
  if (typeof buttons === "object" && buttons.OkCancelCustom) {
    return buttons.OkCancelCustom[window.confirm(text) ? 0 : 1];
  }
  window.alert(text);
  return typeof buttons === "object" ? buttons.OkCustom : "Ok";
}

export function installBridge() {
  const events = createEvents();

  async function invoke(cmd: string, args: Args = {}) {
    const path = args.path ?? args.paths?.[0] ?? "";
    switch (cmd) {
      // The desktop sends these updates after transfers. The web client has
      // no system tray or local Discord connection to synchronize.
      case "sync_tray_labels":
      case "sync_channels_tray":
      case "rpc_set_source":
      case "rpc_clear_source":
      case "rpc_set_idle_stats": return;
      case "plugin:event|listen": return events.listen(args.event!, args.handler!);
      case "plugin:event|unlisten": return events.unregister(args.eventId!);
      case "plugin:window|is_focused": return document.hasFocus();
      case "plugin:window|is_visible": return !document.hidden;
      case "plugin:window|scale_factor": return window.devicePixelRatio || 1;
      case "plugin:window|inner_size": return { width: innerWidth, height: innerHeight };
      case "plugin:window|set_focus": return window.focus();
      case "plugin:window|set_title": document.title = args.value ?? ""; return;
      case "plugin:notification|is_permission_granted": return window.Notification?.permission === "granted";
      case "plugin:app|version": return __APP_VERSION__;
      case "plugin:app|name": return "LibreGet";
      case "plugin:app|identifier": return "com.openselena.libreget";
      case "plugin:path|resolve_directory":
        if (args.directory === 6) return downloads;
        break;
      case "plugin:dialog|open": return pick(args.options ?? {}, "open");
      case "plugin:dialog|save": return pick(args.options ?? {}, "save");
      case "plugin:dialog|message": return message(args.message ?? "", args.buttons);
      case "plugin:clipboard-manager|read_text":
        if (!navigator.userActivation?.isActive || !document.hasFocus()) return null;
        return navigator.clipboard.readText();
      case "plugin:clipboard-manager|write_text":
        if (!navigator.userActivation?.isActive || !document.hasFocus()) return;
        return navigator.clipboard.writeText(args.text ?? args.value ?? "");
      case "plugin:shell|open":
      case "plugin:opener|open_url": return openTab(args.url ?? path);
      case "open_path_default":
      case "plugin:opener|open_path": {
        const url = openFileURL(path);
        if (url) {
          let folder;
          try {
            folder = await isDirectory(path);
          } catch {
            return pick({ directory: true }, "browse", downloads);
          }
          if (!folder) return openTab(url);
        }
        return pick({ directory: true }, "browse", path);
      }
      case "reveal_file":
      case "plugin:opener|reveal_item_in_dir": return pick({}, "browse", path);
      case "media_stream_url": return mediaURL(path);
    }
    const reply = await request<{ result: unknown }>("/api/invoke", { cmd, args });
    return reply.result;
  }

  Object.assign(window, {
    isTauri: true,
    __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
      transformCallback: events.transformCallback,
      runCallback: events.runCallback,
      unregisterCallback: events.unregister,
      convertFileSrc: mediaURL,
      invoke,
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: {
      unregisterListener: (_event: string, id: number) => events.unregister(id),
    },
  });

  for (const name of ["focus", "blur", "resize"]) {
    window.addEventListener(name, () => events.deliver({
      event: "tauri://" + name,
      payload: name === "resize" ? { width: innerWidth, height: innerHeight } : null,
    }));
  }
  const torrentInput = (target: EventTarget | null) =>
    target instanceof HTMLInputElement && target.hasAttribute("data-web-torrent") ? target : null;
  const chatPane = (target: EventTarget | null) =>
    target instanceof Element ? target.closest<HTMLElement>("[data-web-chat]") : null;
  window.addEventListener("dragover", e => {
    if (e.dataTransfer?.types.includes("Files") && (torrentInput(e.target) || chatPane(e.target))) {
      e.preventDefault();
    }
  });

  window.addEventListener("drop", async e => {
    const files = Array.from(e.dataTransfer?.files ?? []);
    if (!files.length) return;
    e.preventDefault();
    const input = torrentInput(e.target);
    const pane = input ? null : chatPane(e.target);
    const chat = pane?.dataset.webChat;
    if (!input && !pane) return;
    e.stopImmediatePropagation();
    const position = { x: e.clientX, y: e.clientY };
    try {
      if (input) {
        const torrent = files.find(file => file.name.endsWith(".torrent"));
        if (!torrent) return;
        const [path] = await upload([torrent]);
        if (input.isConnected) {
          input.value = path;
          input.dispatchEvent(new Event("input", { bubbles: true }));
        }
        return;
      }
      const paths = await upload(files);
      if (!pane?.isConnected || pane.dataset.webChat !== chat) return;
      events.deliver({ event: "tauri://drag-drop", payload: { paths, position } });
    } catch (error) {
      events.deliver({ event: "tauri://drag-leave", payload: {} });
      window.alert(String(error));
    }
  }, true);
}
