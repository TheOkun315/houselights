<script lang="ts">
  import * as api from "./api";
  import type { Show } from "./api";
  import { app, spot } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { pieces, t, tn } from "./i18n.svelte";

  // Parts of another HouseLights show, brought into this one. Its phone PIN, OSC and panel settings never come along
  // (HouseLights leaves them out when it reads the file).
  let { name, show: other, onclose }: { name: string; show: Show; onclose: () => void } = $props();

  let lights = $state(true);
  let places = $state(true);
  let stage = $state(true);
  let groups = $state(true);
  let presets = $state(true);
  let effects = $state(true);
  let scenes = $state(true);
  let cues = $state(true);
  let macros = $state(true);
  let midi = $state(true);
  let followed = $state(true);
  // Scenes are built from presets and effects; the cue list, macros, MIDI notes and ProPresenter rules start scenes.
  // Only those the other show has: a part that is not listed cannot be unticked either.
  const needed = $derived(
    (cues && other.cues.length > 0) || (macros && other.macros.length > 0) || (midi && other.midi.mappings.length > 0) || (followed && other.proPresenter.rules.length > 0),
  );
  $effect(() => { if (needed) scenes = true; });
  $effect(() => { if (scenes) { presets = true; effects = true; } });

  const have = $derived(new Set(app.show.fixtures.map((f) => f.id)));
  const matched = $derived(other.fixtures.filter((f) => have.has(f.id)).length);
  const missing = $derived(lights ? [] : other.fixtures.filter((f) => !have.has(f.id)));
  const usesLights = $derived(groups || presets || effects || scenes);
  const anything = $derived(lights || (places && matched > 0) || stage || groups || presets || effects || scenes || cues || macros || midi || followed);

  type Part = { key: string; label: string; detail: string; count: number; get: () => boolean; set: (v: boolean) => void; locked?: boolean };
  const parts = $derived<Part[]>([
    { key: "stage", label: t("showImport.stagePlan"), detail: tn("showImport.stageObjects", other.stage.length), count: other.stage.length, get: () => stage, set: (v) => (stage = v) },
    { key: "groups", label: t("showImport.groupsLabel"), detail: tn("showImport.groups", other.groups.length), count: other.groups.length, get: () => groups, set: (v) => (groups = v) },
    { key: "presets", label: t("showImport.presetsLabel"), detail: tn(scenes ? "showImport.presetsNeeded" : "showImport.presets", other.presets.length), count: other.presets.length, get: () => presets, set: (v) => (presets = v), locked: scenes },
    { key: "effects", label: t("showImport.effectsLabel"), detail: tn(scenes ? "showImport.effectsNeeded" : "showImport.effects", other.effects?.length ?? 0), count: other.effects?.length ?? 0, get: () => effects, set: (v) => (effects = v), locked: scenes },
    { key: "scenes", label: t("showImport.scenesLabel"), detail: tn(needed ? "showImport.scenesNeeded" : "showImport.scenes", other.scenes.length), count: other.scenes.length, get: () => scenes, set: (v) => (scenes = v), locked: needed },
    { key: "cues", label: t("showImport.cuesLabel"), detail: tn("showImport.cues", other.cues.length), count: other.cues.length, get: () => cues, set: (v) => (cues = v) },
    { key: "macros", label: t("showImport.macrosLabel"), detail: tn("showImport.macros", other.macros.length), count: other.macros.length, get: () => macros, set: (v) => (macros = v) },
    { key: "midi", label: t("showImport.midiLabel"), detail: tn("showImport.midi", other.midi.mappings.length), count: other.midi.mappings.length, get: () => midi, set: (v) => (midi = v) },
    { key: "proPresenter", label: t("showImport.proPresenterLabel"), detail: tn("showImport.proPresenter", other.proPresenter.rules.length), count: other.proPresenter.rules.length, get: () => followed, set: (v) => (followed = v) },
  ]);

  async function make() {
    const current = $state.snapshot(app.show);
    const from = $state.snapshot(other);
    const kept = new Map(current.fixtures.map((f) => [f.id, f]));
    const show = { ...current, name: current.fixtures.length ? current.name : name };
    if (lights) {
      const used = new Set(from.fixtures.map((f) => f.profile));
      const brought = from.profiles.filter((p) => used.has(p.id));
      const ids = new Set(brought.map((p) => p.id));
      show.profiles = [...current.profiles.filter((p) => !ids.has(p.id)), ...brought];
      show.fixtures = from.fixtures.map((f, n) => {
        if (places) return f;
        const before = kept.get(f.id);
        return { ...f, ...(before ? { x: before.x, y: before.y } : spot(n)) };
      });
    } else if (places) {
      const place = new Map(from.fixtures.map((f) => [f.id, f]));
      show.fixtures = current.fixtures.map((f) => {
        const p = place.get(f.id);
        return p ? { ...f, x: p.x, y: p.y } : f;
      });
    }
    if (stage) show.stage = from.stage;
    if (groups) show.groups = from.groups;
    if (presets) show.presets = from.presets;
    if (effects) show.effects = from.effects ?? [];
    if (scenes) show.scenes = from.scenes;
    if (cues) show.cues = from.cues;
    if (macros) show.macros = from.macros;
    if (midi) show.midi = { ...current.midi, mappings: from.midi.mappings };
    if (followed) show.proPresenter = { ...current.proPresenter, rules: from.proPresenter.rules };
    if (!(await app.mayReplace())) return;
    if (await app.load(() => api.replaceShow(show))) onclose();
  }
</script>

<Modal title={t("showImport.title", { name })} width={640} submit={t("showImport.submit")} disabled={!anything} {onclose} onsubmit={make}>
  <p>{t("showImport.intro")}</p>
  <div class="choices">
    <label><input type="checkbox" bind:checked={lights} />
      <span>{#each pieces("showImport.lightsOption", { lights: tn("showImport.lights", other.fixtures.length) }) as p}{#if p.slot === "label"}<b>{t("showImport.lightsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={places} />
      <span>{#each pieces(lights ? "showImport.placesOption" : matched ? "showImport.placesOptionMove" : "showImport.placesOptionNone", { lights: tn("showImport.lights", matched) }) as p}{#if p.slot === "label"}<b>{t("showImport.placesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {#each parts as part (part.key)}
      {#if part.count}
        <label><input type="checkbox" checked={part.get()} disabled={part.locked} onchange={(e) => part.set(e.currentTarget.checked)} />
          <span><b>{part.label}</b> {part.detail}</span></label>
      {/if}
    {/each}
  </div>
  {#if missing.length && usesLights}
    <p class="warn small">{#each pieces(missing.length === 1 ? "showImport.missingOne" : "showImport.missingMany", { count: missing.length }) as p}{#if p.slot === "lights"}<b>{t("showImport.lightsName")}</b>{:else}{p.text}{/if}{/each}</p>
  {/if}
  <p class="muted small">{t("showImport.neverBrought")}</p>
  <p class="muted small">{#each pieces("showImport.backup") as p}{#if p.slot === "newShow"}<b>{t("showImport.menuNewShow")}</b>{:else if p.slot === "saveAs"}<b>{t("showImport.menuSaveAs")}</b>{:else}{p.text}{/if}{/each}</p>
</Modal>

<style>
  .choices { display: grid; gap: 8px; margin: 8px 0 12px; }
  .choices label { display: flex; gap: 10px; align-items: flex-start; line-height: 1.35; }
  .choices input { margin-top: 3px; }
  .warn { color: var(--accent); }
</style>
