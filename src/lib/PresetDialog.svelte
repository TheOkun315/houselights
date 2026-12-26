<script lang="ts">
  import * as api from "./api";
  import type { Part } from "./api";
  import { PALETTE, app, newId } from "./app.svelte";
  import { t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";
  import Swatches from "./Swatches.svelte";

  // Saves the selected lights as a new preset. Presets are changed in the preset editor.
  let { onclose }: { onclose: () => void } = $props();

  const PART_IDS: Part[] = ["intensity", "color", "position", "other"];
  let name = $state("");
  let color = $state(PALETTE[(app.show.presets.length + 5) % PALETTE.length]);
  let parts = $state<Part[]>(["intensity", "color"]);
  const some = app.selected.length > 0 && app.selected.length < app.show.fixtures.length;
  let lights = $state(some ? "selected" : "all");
  /** Only offer the kinds of channel these lights have. */
  const offered = $derived.by(() => {
    const ids = lights === "all" ? app.show.fixtures.map((f) => f.id) : app.selected;
    const kinds = new Set(ids.flatMap((id) => {
      const f = app.show.fixtures.find((x) => x.id === id);
      return (f && app.profile(f.profile)?.channels.map((c) => app.partOf(id, c.name))) || [];
    }));
    return PART_IDS.filter((p) => kinds.has(p) || p === "intensity");
  });

  async function save() {
    const done = await app.load(() =>
      api.recordPreset({
        id: newId(name),
        name: name.trim(),
        color,
        fixtures: lights === "all" ? app.show.fixtures.map((f) => f.id) : [...app.selected],
        parts: parts.filter((p) => offered.includes(p)),
      }, app.aside),
    );
    if (done) onclose();
  }
</script>

<Modal title={t("preset.title")} submit={t("preset.title")} disabled={!name.trim() || !parts.some((p) => offered.includes(p))} {onclose} onsubmit={save}>
  <!-- svelte-ignore a11y_autofocus -->
  <label class="field"><span>{t("preset.name")}</span><input autofocus bind:value={name} placeholder={t("preset.namePlaceholder")} /></label>
  <div class="field">
    <span>{t("preset.whatItSets")}</span>
    {#each offered as part (part)}
      <label class="row"><input type="checkbox" bind:group={parts} value={part} /> <span>{t(`parts.${part}`)}</span></label>
    {/each}
    <small class="muted">{t("preset.apartHelp")}</small>
  </div>
  <div class="field">
    <span>{t("preset.lights")}</span>
    <label class="row"><input type="radio" bind:group={lights} value="all" /> <span>{t("preset.allLights", { count: app.show.fixtures.length })}</span></label>
    <label class="row"><input type="radio" bind:group={lights} value="selected" disabled={!app.selected.length} /> <span>{t("preset.onlySelected", { count: app.selected.length })}</span></label>
  </div>
  <div class="field"><span>{t("preset.colorOnScreen")}</span><Swatches bind:color /></div>
</Modal>

<style>
  input[type="radio"], input[type="checkbox"] { min-height: 0; accent-color: var(--accent); }
</style>
