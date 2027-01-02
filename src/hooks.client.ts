// Install the transport before the root layout requests settings.
export async function init() {
  if (import.meta.env.VITE_LIBREGET_WEB === "1" && !("__TAURI_INTERNALS__" in window)) {
    const { installBridge } = await import("$lib/web/bridge");
    installBridge();
  }
}
