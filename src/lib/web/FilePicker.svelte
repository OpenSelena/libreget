<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "$lib/i18n";
  import DialogContainer from "$components/dialog/DialogContainer.svelte";
  import {
    basename, createPath, downloads, initialFolder, isDirectory, listFiles, matchesFilter, openFileURL,
    parent, upload, type Choice, type Entry, type PickerMode, type PickerOptions,
  } from "./files";

  const { options, mode, focusPath, finish }: {
    options: PickerOptions;
    mode: PickerMode;
    focusPath: string;
    finish: (value: Choice) => void;
  } = $props();

  const saving = $derived(mode === "save");
  const browsing = $derived(mode === "browse");
  const multiple = $derived(!!options.multiple);
  const folders = $derived(!browsing && !!options.directory);
  const extensions = $derived(options.filters?.flatMap(filter => filter.extensions) ?? []);
  let folder = $state(downloads);
  let name = $state("");
  let items = $state<Entry[]>([]);
  let selected = $state<string[]>([]);
  let problem = $state("");
  let busy = $state(false);
  let fileInput = $state<HTMLInputElement>();
  let visible = $derived(items.filter(item =>
    item.directory || (!folders && !saving && matchesFilter(item.name, extensions)),
  ));
  let title = $derived(options.title || (saving ? $t("tools.sub.format") : browsing ? $t("nav.downloads")
    : folders ? $t("convert.select_folder") : multiple ? $t("convert.select_files") : $t("p2p.select_file")));

  function toggle(path: string) {
    selected = !multiple ? [path] : selected.includes(path)
      ? selected.filter(current => current !== path) : [...selected, path];
  }

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    problem = "";
    try {
      await action();
    } catch (error) {
      problem = String(error);
    } finally {
      busy = false;
    }
  }

  async function show(path: string) {
    items = await listFiles(path);
    if (!multiple) selected = [];
    folder = path;
  }

  onMount(() => {
    const start = browsing ? focusPath : options.defaultPath ?? "";
    if (saving) name = basename(start);
    void run(async () => {
      let first: string | undefined;
      try {
        const folderFirst = options.directory || (browsing && await isDirectory(start));
        first = initialFolder(start, folderFirst);
        await show(first);
      } catch (error) {
        if (first === downloads) throw error;
        await show(downloads);
      }
    });
  });

  function createFolder() {
    const next = window.prompt($t("telegram.nav.folder_name_placeholder"))?.trim();
    if (next) void run(async () => show(await createPath("mkdir", folder, next)));
  }

  function submit() {
    if (saving) {
      let filename = name.trim();
      if (extensions.length && !extensions.includes("*") && !filename.includes(".")) filename += "." + extensions[0];
      if (!matchesFilter(filename, extensions)) {
        problem = $t("web.invalid_path") as string;
        return;
      }
      void run(async () => finish(await createPath("save", folder, filename)));
    } else {
      const paths = folders ? [folder] : selected;
      finish(multiple ? paths : paths[0]);
    }
  }

  function importFiles() {
    if (!fileInput) return;
    const files = Array.from(fileInput.files ?? []);
    if (!files.length) return;
    fileInput.value = "";
    void run(async () => {
      const paths = await upload(files);
      finish(multiple ? [...selected, ...paths] : paths[0]);
    });
  }
</script>

<DialogContainer isOpen titleId="web-picker-title" onClose={() => finish(null)}>
  {#snippet children()}
    <header class="sheet-head"><h2 class="sheet-title" id="web-picker-title">{title}</h2></header>
    <div class="sheet-body">
      <div class="btn-row">
        {#if folder !== downloads}
          <button type="button" class="btn btn-ghost" disabled={busy} onclick={() => run(() => show(parent(folder)))}>
            {$t("web.up")}
          </button>
        {/if}
        <span class="mono">{$t("nav.downloads")}{folder.slice(downloads.length)}</span>
      </div>
      <ul class="sheet-list">
        {#each visible as item (item.name)}
          {@const path = folder + "/" + item.name}
          <li>
            {#if item.directory}
              <button type="button" class="btn btn-ghost" disabled={busy} onclick={() => run(() => show(path))}>
                {item.name}/
              </button>
            {:else if browsing}
              <a class="btn btn-ghost" class:current={path === focusPath} href={openFileURL(path)}
                target={item.preview ? "_blank" : undefined} download={item.preview ? undefined : item.name}
                rel="noopener noreferrer external">{item.name}</a>
            {:else}
              <label class="sheet-option">
                <input type={multiple ? "checkbox" : "radio"} name="web-file" disabled={busy}
                  checked={selected.includes(path)} onchange={() => toggle(path)} />
                <span class="sheet-option-text">{item.name}</span>
              </label>
            {/if}
          </li>
        {:else}
          <li class="sheet-option">{busy ? $t("common.loading") : $t("web.empty")}</li>
        {/each}
      </ul>
      {#if saving}
        <input class="input" placeholder={$t("web.name")} aria-label={$t("web.name")} bind:value={name}
          onkeydown={e => { if (e.key === "Enter" && !busy && name.trim()) submit(); }} />
      {/if}
      {#if folders || saving}
        <button type="button" class="btn btn-secondary" disabled={busy} onclick={createFolder}>{$t("telegram.nav.new_folder")}</button>
      {:else if !browsing}
        <p>{$t("web.import_hint")}</p>
        <input type="file" hidden bind:this={fileInput} {multiple} onchange={importFiles}
          accept={extensions.includes("*") ? undefined : extensions.map(ext => "." + ext).join(",")} />
      {/if}
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    </div>
    <footer class="sheet-foot">
      {#if !browsing && !folders && !saving}
        <button type="button" class="btn btn-secondary" disabled={busy} onclick={() => fileInput?.click()}>
          {$t("web.import_file")}
        </button>
      {/if}
      <button type="button" class="btn btn-ghost" onclick={() => finish(null)}>{browsing ? $t("common.close") : $t("common.cancel")}</button>
      {#if !browsing}
        <button type="button" class="btn btn-primary" onclick={submit}
          disabled={busy || (saving ? !name.trim() : !folders && !selected.length)}>
          {saving ? $t("tools.common.save") : folders ? $t("convert.select_folder") : $t("settings.download.choose_folder")}
        </button>
      {/if}
    </footer>
  {/snippet}
</DialogContainer>

<style>
  .sheet-body { overflow-wrap: anywhere; }
  .sheet-list .btn {
    max-width: 100%;
    height: auto;
    min-height: 36px;
    white-space: normal;
    text-align: start;
  }
  .current { background: var(--selection); font-weight: 700; }
  .problem { color: var(--danger); }
</style>
