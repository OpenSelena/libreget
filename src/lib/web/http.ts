import { get } from "svelte/store";
import { t } from "$lib/i18n";

// Match the transport's JSON error codes to the current UI language.
// Leave application command errors (including structured errors) intact.
export async function request<T>(url: string, data?: object): Promise<T> {
  const headers = new Headers({ "X-LIBREGET": "1" });
  const body = data instanceof Blob ? data : JSON.stringify(data);
  if (typeof body === "string") headers.set("Content-Type", "application/json");
  const response = await fetch(url, {
    method: body === undefined ? "GET" : "POST", body, headers,
    cache: "no-store", credentials: "omit", redirect: "error",
  }).catch(() => { throw get(t)("web.disconnected"); });
  const reply = await response.json();
  if (typeof reply.error === "string" && reply.error.startsWith("web.")) {
    throw get(t)(reply.error);
  }
  if (reply.error !== undefined) throw reply.error;
  if (!response.ok) throw get(t)("web.invalid_request");
  return reply;
}
