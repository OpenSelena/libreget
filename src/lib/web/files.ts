import { get } from "svelte/store";
import { t } from "$lib/i18n";
import { request } from "./http";

export const downloads = "/home/desktop/Downloads";
const imports = "/tmp/libreget-imports";
export type Entry = { name: string; directory: boolean; preview: boolean };
export type PickerOptions = {
  title?: string;
  defaultPath?: string;
  directory?: boolean;
  multiple?: boolean;
  filters?: { extensions: string[] }[];
};
export type PickerMode = "open" | "save" | "browse";
export type Choice = string | string[] | null;

function endpoint(operation: string, params: Record<string, string>) {
  return "/files/" + operation + "?" + new URLSearchParams(params);
}

export const basename = (path: string) => path.slice(path.lastIndexOf("/") + 1);
export const parent = (path: string) => path.slice(0, path.lastIndexOf("/"));

export function initialFolder(path: string, directory: boolean) {
  const folder = directory ? path : parent(path);
  return folder.startsWith(downloads + "/") && !folder.split("/").includes("..") ? folder : downloads;
}

function fileURL(operation: "media" | "open", path: string) {
  if (!path || !(path.startsWith(downloads + "/") || path.startsWith(imports + "/"))
      || path.split("/").includes("..")) return "";
  return new URL(endpoint(operation, { path }), location.origin).href;
}

export const mediaURL = (path: string) => fileURL("media", path);
export const openFileURL = (path: string) => fileURL("open", path);

export async function listFiles(path: string) {
  return (await request<{ items: Entry[] }>(endpoint("list", { path }))).items;
}

export async function isDirectory(path: string) {
  if (path === downloads) return true;
  if (!path.startsWith(downloads + "/")) return false;
  const entries = await listFiles(parent(path));
  return entries.some(item => item.name === basename(path) && item.directory);
}

export async function createPath(operation: "mkdir" | "save", path: string, name: string) {
  return (await request<{ path: string }>(endpoint(operation, { path, name }), {})).path;
}

export async function upload(files: File[]) {
  if (files.some(file => file.size > 256 * 1024 ** 2)) throw get(t)("web.file_too_large");
  const paths = [];
  for (const file of files) {
    const { path } = await request<{ path: string }>(endpoint("upload", { name: file.name }), file);
    paths.push(path);
  }
  return paths;
}

export function matchesFilter(name: string, extensions: string[]) {
  return !extensions.length || extensions.includes("*") ||
    extensions.some(ext => name.toLowerCase().endsWith("." + ext.toLowerCase()));
}

export function openTab(url: string) {
  if (!/^https?:\/\//i.test(url)) throw get(t)("web.invalid_request");
  const parsed = new URL(url);
  if (parsed.username || parsed.password) throw get(t)("web.invalid_request");
  window.open(parsed.href, "_blank", "noopener,noreferrer");
}

export async function pick(options: PickerOptions, mode: PickerMode, focusPath = "") {
  const [{ mount, unmount }, { default: FilePicker }] = await Promise.all([
    import("svelte"), import("./FilePicker.svelte"),
  ]);
  return new Promise<Choice>(resolve => {
    const picker = mount(FilePicker, {
      target: document.body,
      props: {
        options, mode, focusPath,
        finish: (value: Choice) => {
          void unmount(picker);
          resolve(value);
        },
      },
    });
  });
}
