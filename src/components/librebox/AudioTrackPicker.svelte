<script lang="ts">
  import { tick } from "svelte";
  import { locale, t } from "$lib/i18n";
  import {
    groupAudioTracks,
    streamLabel,
    trackLabel,
    type AudioOutput,
    type FormatInfo,
  } from "$lib/home/audio-track";

  let {
    formats,
    loading,
    error,
    onLoad,
    selected,
    onChoose,
    audioOnly,
    defaultOutput,
    output = $bindable(null),
  }: {
    formats: FormatInfo[];
    loading: boolean;
    error: string | null;
    onLoad: () => Promise<void>;
    selected: string | null;
    onChoose: (id: string | null) => void;
    audioOnly: boolean;
    defaultOutput?: string;
    output?: AudioOutput;
  } = $props();

  let tracks = $derived(groupAudioTracks(formats));
  let current = $derived(tracks.find(track => track.streams.some(f => f.format_id === selected)));
  let grouped = $derived(tracks.length > 1 || !!tracks[0]?.language);
  let fields: HTMLDivElement;

  async function loadTracks() {
    await onLoad();
    await tick();
    // Keep keyboard focus when the trigger is replaced, unless the user moved on.
    if (document.activeElement === document.body) {
      fields?.querySelector<HTMLElement>("button, select:not(:disabled)")?.focus();
    }
  }
</script>

<div class="audio-fields" bind:this={fields}>
  {#if !formats.length}
    <button class="btn" type="button" disabled={loading} aria-busy={loading} onclick={loadTracks}>
      {#if loading}<span class="spinner" aria-hidden="true"></span>{/if}
      {$t("librebox.quality_audio")} · {$t("librebox.view_formats")}
    </button>
  {:else}
    {#if grouped}
      <label class="field">
        <span class="field-label">{$t("librebox.quality_audio")} · {$t("onboarding.language_label")}</span>
        <select
          class="select"
          value={current?.streams[0].format_id ?? ""}
          onchange={e => onChoose(e.currentTarget.value || null)}
        >
          <option value="">{$t("convert.auto")}</option>
          {#each tracks as track (track.streams[0].format_id)}
            <option value={track.streams[0].format_id}>
              {trackLabel(track, $locale ?? "en", $t("convert.original"))}
            </option>
          {/each}
        </select>
      </label>
    {/if}
    {#if !grouped || current}
      <label class="field">
        <span class="field-label">{$t(grouped ? "convert.audio_bitrate" : "librebox.quality_audio")}</span>
        <select
          class="select"
          disabled={!tracks.length}
          value={selected ?? ""}
          onchange={e => onChoose(e.currentTarget.value || null)}
        >
          {#if !grouped}<option value="">{$t("convert.auto")}</option>{/if}
          {#each (current ?? tracks[0])?.streams ?? [] as stream (stream.format_id)}
            <option value={stream.format_id}>{streamLabel(stream, grouped)}</option>
          {/each}
        </select>
      </label>
    {/if}
  {/if}
  {#if audioOnly}
    <label class="field output">
      <span class="field-label">{$t("convert.output_format")}</span>
      <select class="select" bind:value={output}>
        <option value={null}>{$t("convert.auto")}{#if defaultOutput} · {defaultOutput.toUpperCase()}{/if}</option>
        <option value="mp3">MP3</option>
        <option value="m4a">M4A</option>
      </select>
    </label>
  {/if}
</div>
{#if error}<span class="field-error" role="alert">{error}</span>{/if}

<style>
  .audio-fields {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--space-2);
  }

  .field {
    flex: 1 1 12rem;
  }

  .output {
    flex: 0 1 10rem;
  }

  .select {
    width: 100%;
    max-width: 100%;
    min-width: 0;
    text-overflow: ellipsis;
  }
</style>
