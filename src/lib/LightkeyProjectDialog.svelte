<script lang="ts">
  import * as api from "./api";
  import type { LightkeyProject } from "./api";
  import { app, spot } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { message, pieces, t, tn } from "./i18n.svelte";

  let { name, project, onclose }: { name: string; project: LightkeyProject; onclose: () => void } = $props();

  // What to bring in. Anything not ticked stays as it is in the current show, so a show can be built up in steps
  // (lights first, scenes later): Lightkey's ids stay the same each time the same project is imported.
  let lights = $state(true);
  let places = $state(true);
  let presets = $state(true);
  let scenes = $state(true);
  // svelte-ignore state_referenced_locally
  let midi = $state(project.midi.length > 0);
  // Scenes are built from presets, and MIDI notes start scenes.
  $effect(() => { if (scenes) presets = true; });
  $effect(() => { if (midi && project.midi.length) scenes = true; });

  const have = $derived(new Set(app.show.fixtures.map((f) => f.id)));
  // Lights the chosen presets and scenes use that would not be in the show.
  const missing = $derived(lights ? [] : project.fixtures.filter((f) => !have.has(f.id)));
  const matched = $derived(project.fixtures.filter((f) => have.has(f.id)).length);
  const anything = $derived(lights || (places && matched > 0) || presets || scenes || midi);

  async function make() {
    const current = $state.snapshot(app.show);
    const kept = new Map(current.fixtures.map((f) => [f.id, f]));
    const show = { ...current, name: app.show.fixtures.length ? current.name : name };
    if (lights) {
      const used = new Set(project.fixtures.map((f) => f.profile));
      show.profiles = [...current.profiles.filter((p) => !used.has(p.id)), ...project.profiles];
      show.fixtures = project.fixtures.map((f, n) => {
        const before = kept.get(f.id);
        // What was added here, and Lightkey knows nothing about, stays when the same project comes in again.
        const ours = before ? { description: before.description, house: before.house, outOfOrder: before.outOfOrder, limit: before.limit,
          shape: before.shape, upright: before.upright, dots: before.dots } : {};
        if (places) return { ...f, ...ours };
        return { ...f, ...ours, ...(before ? { x: before.x, y: before.y, copies: before.copies } : { ...spot(n), copies: [] }) };
      });
    } else if (places) {
      const place = new Map(project.fixtures.map((f) => [f.id, f]));
      show.fixtures = current.fixtures.map((f) => {
        const p = place.get(f.id);
        return p ? { ...f, x: p.x, y: p.y, copies: p.copies } : f;
      });
    }
    // What is drawn on the plan comes along with the places, unless something is drawn here already.
    if (places && !current.stage.length)
      show.stage = project.stage.map((o) => ({ ...o, label: o.label ? t(`lightkey.drawn.${o.label}`) : "" }));
    if (presets) show.presets = project.presets;
    if (scenes) show.scenes = project.cues;
    if (midi && project.midi.length) show.midi = { ...current.midi, mappings: project.midi };
    if (!(await app.mayReplace())) return;
    if (await app.load(() => api.replaceShow(show))) onclose();
  }
</script>

<Modal title={t("lightkey.title", { name })} width={620} submit={t("lightkey.submit")} disabled={!anything} {onclose} onsubmit={make}>
  <p>{t("lightkey.intro", { version: project.version })}</p>
  <div class="choices">
    <label><input type="checkbox" bind:checked={lights} />
      <span>{#each pieces("lightkey.lightsOption", { lights: tn("lightkey.lights", project.fixtures.length), types: tn("lightkey.deviceTypes", project.profiles.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.lightsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={places} />
      <span>{#each pieces(lights ? "lightkey.placesOption" : matched ? "lightkey.placesOptionMove" : "lightkey.placesOptionNone", { lights: tn("lightkey.lights", matched) }) as p}{#if p.slot === "label"}<b>{t("lightkey.placesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={presets} disabled={scenes} />
      <span>{#each pieces(scenes ? "lightkey.presetsOptionNeeded" : "lightkey.presetsOption", { presets: tn("lightkey.presets", project.presets.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.presetsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={scenes} disabled={midi && project.midi.length > 0} />
      <span>{#each pieces(project.cues.length ? "lightkey.scenesOptionNamed" : "lightkey.scenesOption", { cues: tn("lightkey.cues", project.cues.length), names: project.cues.map((c) => c.name).join(", ") }) as p}{#if p.slot === "label"}<b>{t("lightkey.scenesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {#if project.midi.length}
      <label><input type="checkbox" bind:checked={midi} />
        <span>{#each pieces("lightkey.midiOption", { notes: tn("lightkey.midiNotes", project.midi.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.midiLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {/if}
  </div>
  {#if missing.length && (presets || scenes)}
    <p class="warn small">{#each pieces(missing.length === 1 ? "lightkey.missingOne" : "lightkey.missingMany", { count: missing.length }) as p}{#if p.slot === "lights"}<b>{t("lightkey.lightsName")}</b>{:else}{p.text}{/if}{/each}</p>
  {/if}
  <p class="muted small">{t(scenes ? "lightkey.noteScenes" : "lightkey.note")}</p>
  {#if project.notes.length}
    <h3>{t("lightkey.goodToKnow")}</h3>
    {#each project.notes as note, i (i)}<p class="small">{message(note)}</p>{/each}
  {/if}
  <p class="muted small">{#each pieces("lightkey.backup") as p}{#if p.slot === "newShow"}<b>{t("lightkey.menuNewShow")}</b>{:else if p.slot === "saveAs"}<b>{t("lightkey.menuSaveAs")}</b>{:else}{p.text}{/if}{/each}</p>
</Modal>

<style>
  .choices { display: grid; gap: 8px; margin: 8px 0 12px; }
  .choices label { display: flex; gap: 10px; align-items: flex-start; line-height: 1.35; }
  .choices input { margin-top: 3px; }
  .warn { color: var(--accent); }
  h3 { margin: 12px 0 4px; font-size: 13px; }
  p.small { margin: 4px 0; }
</style>
