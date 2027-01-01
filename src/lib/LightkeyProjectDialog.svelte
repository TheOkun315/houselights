<script lang="ts">
  import type { LightkeyProject, Show } from "./api";
  import { app, spot } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { message, pieces, t, tn } from "./i18n.svelte";
  import { bring, type InShow } from "./features.svelte";
  import ImportUses from "./ImportUses.svelte";
  import MergeChoice from "./MergeChoice.svelte";
  import { hasContent, merge, repeatable, type MergeWay } from "./merge";

  let { name, project, onclose }: { name: string; project: LightkeyProject; onclose: () => void } = $props();

  // What to bring in. Anything not ticked stays as it is in the current show, so a show can be built up in steps
  // (lights first, scenes later): Lightkey's ids stay the same each time the same project is imported.
  let lights = $state(true);
  let places = $state(true);
  /** Lightkey draws the stage from the front: for the front view, never the one from above (Sam, 28 Dec). */
  // svelte-ignore state_referenced_locally
  let drawn = $state(!app.show.front?.length);
  let presets = $state(true);
  let scenes = $state(true);
  // svelte-ignore state_referenced_locally
  let midi = $state(project.midi.length > 0);
  // Scenes are built from presets, and MIDI notes start scenes.
  $effect(() => { if (scenes) presets = true; });
  $effect(() => { if (midi && project.midi.length) scenes = true; });

  const have = $derived(new Set(app.show.fixtures.map((f) => f.id)));
  const matched = $derived(project.fixtures.filter((f) => have.has(f.id)).length);
  const anything = $derived(lights || drawn || (places && matched > 0) || presets || scenes || midi);

  let way = $state<MergeWay>("replace");
  /** With nothing here yet there is nothing to ask. */
  const here = $derived(hasContent(app.show));

  /** The show with the ticked parts of the project in it. */
  const signs = repeatable();
  const merged = (show: Show) => {
    const current = structuredClone(show);
    const kept = new Map(current.fixtures.map((f) => [f.id, f]));
    const fixtures = project.fixtures.map((f, n) => {
      const before = kept.get(f.id);
      // What was added here, and Lightkey knows nothing about, stays when the same project comes in again.
      const ours = before ? { description: before.description, house: before.house, outOfOrder: before.outOfOrder, limit: before.limit,
        shape: before.shape, upright: before.upright, dots: before.dots, lands: before.lands } : {};
      if (places) return { ...f, ...ours };
      return { ...f, ...ours, ...(before ? { x: before.x, y: before.y, high: before.high, copies: before.copies } : { ...spot(n), copies: [] }) };
    });
    if (!lights && places) {
      const place = new Map(project.fixtures.map((f) => [f.id, f]));
      current.fixtures = current.fixtures.map((f) => {
        const p = place.get(f.id);
        return p ? { ...f, x: p.x, y: p.y, high: p.high, copies: p.copies } : f;
      });
    }
    return merge(current, {
      ...(lights ? { profiles: project.profiles, fixtures } : { knownLights: project.fixtures }),
      ...(drawn ? { front: project.stage.map((o) => ({ ...o, label: o.label ? t(`lightkey.drawn.${o.label}`) : "" })) } : {}),
      ...(presets ? { presets: project.presets } : {}),
      ...(scenes ? { scenes: project.cues } : {}),
      ...(midi ? { midi: project.midi } : {}),
    }, here ? way : "replace", signs());
  };
  const result = $derived(merged($state.snapshot(app.show) as Show));
  // Lights the chosen parts use that would not be in the show.
  const missing = $derived(result.missing);

  /** What comes in, for the tools that are switched off on this Mac. */
  const coming = $derived({ presets: presets ? project.presets : [] });
  let off = $state<InShow[]>([]);

  async function make() {
    // Into an empty show it becomes a new one, without a file.
    const file = hasContent(app.show) ? app.status.file.path : null;
    if (await app.bringIn((show) => merged(show).show, name)) { bring(coming, off, app.show, file); onclose(); }
  }
</script>

<Modal title={t("lightkey.title", { name })} width={620} submit={t("lightkey.submit")} disabled={!anything} {onclose} onsubmit={make}>
  <p>{t("lightkey.intro", { version: project.version })}</p>
  <div class="choices">
    <label><input type="checkbox" bind:checked={lights} />
      <span>{#each pieces("lightkey.lightsOption", { lights: tn("lightkey.lights", project.fixtures.length), types: tn("lightkey.deviceTypes", project.profiles.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.lightsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={places} />
      <span>{#each pieces(lights ? "lightkey.placesOption" : matched ? "lightkey.placesOptionMove" : "lightkey.placesOptionNone", { lights: tn("lightkey.lights", matched) }) as p}{#if p.slot === "label"}<b>{t("lightkey.placesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {#if project.stage.length}
      <label><input type="checkbox" bind:checked={drawn} />
        <span>{#each pieces("lightkey.drawnOption", { count: project.stage.length }) as p}{#if p.slot === "label"}<b>{t("lightkey.drawnLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {/if}
    <label><input type="checkbox" bind:checked={presets} disabled={scenes} />
      <span>{#each pieces(scenes ? "lightkey.presetsOptionNeeded" : "lightkey.presetsOption", { presets: tn("lightkey.presets", project.presets.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.presetsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    <label><input type="checkbox" bind:checked={scenes} disabled={midi && project.midi.length > 0} />
      <span>{#each pieces(project.cues.length ? "lightkey.scenesOptionNamed" : "lightkey.scenesOption", { cues: tn("lightkey.cues", project.cues.length), names: project.cues.map((c) => c.name).join(", ") }) as p}{#if p.slot === "label"}<b>{t("lightkey.scenesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {#if project.midi.length}
      <label><input type="checkbox" bind:checked={midi} />
        <span>{#each pieces("lightkey.midiOption", { notes: tn("lightkey.midiNotes", project.midi.length) }) as p}{#if p.slot === "label"}<b>{t("lightkey.midiLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {/if}
  </div>
  <ImportUses show={coming} bind:off />
  {#if here}<MergeChoice bind:way {result} />{/if}
  {#if missing.length && (presets || scenes)}
    <p class="warn small">{#each pieces(missing.length === 1 ? "lightkey.missingOne" : "lightkey.missingMany", { count: missing.length }) as p}{#if p.slot === "lights"}<b>{t("lightkey.lightsName")}</b>{:else}{p.text}{/if}{/each}</p>
  {/if}
  <p class="muted small">{t("lightkey.note")}</p>
  {#if project.notes.length}
    <h3>{t("lightkey.goodToKnow")}</h3>
    {#each project.notes as note, i (i)}<p class="small">{message(note)}</p>{/each}
  {/if}
  <p class="muted small">{#each pieces("lightkey.backup") as p}{#if p.slot === "newShow"}<b>{t("lightkey.menuNewShow")}</b>{:else if p.slot === "saveAs"}<b>{t("lightkey.menuSaveAs")}</b>{:else}{p.text}{/if}{/each}</p>
</Modal>

<style>
  .choices { display: grid; gap: 8px; margin: 8px 0 12px; }
  .choices label { display: flex; gap: 10px; align-items: flex-start; line-height: 1.35; }
  .choices input { flex: none; margin-top: 3px; }
  .warn { color: var(--accent); }
  h3 { margin: 12px 0 4px; font-size: 13px; }
  p.small { margin: 4px 0; }
</style>
