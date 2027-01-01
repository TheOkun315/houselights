<script lang="ts">
  import type { Show } from "./api";
  import { app, spot } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { pieces, t, tn } from "./i18n.svelte";
  import { bring, type InShow } from "./features.svelte";
  import ImportUses from "./ImportUses.svelte";
  import MergeChoice from "./MergeChoice.svelte";
  import { hasContent, merge, repeatable, type MergeWay } from "./merge";

  // Parts of another LightUsher show, brought into this one. Its phone PIN, OSC and panel settings never come along
  // (LightUsher leaves them out when it reads the file).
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
  const usesLights = $derived(groups || presets || effects || scenes);
  const anything = $derived(lights || (places && matched > 0) || stage || groups || presets || effects || scenes || cues || macros || midi || followed);

  type Part = { key: string; label: string; detail: string; count: number; get: () => boolean; set: (v: boolean) => void; locked?: boolean };
  const parts = $derived<Part[]>([
    { key: "stage", label: t("showImport.stagePlan"), detail: tn("showImport.stageObjects", other.stage.length + (other.front?.length ?? 0)), count: other.stage.length + (other.front?.length ?? 0), get: () => stage, set: (v) => (stage = v) },
    { key: "groups", label: t("showImport.groupsLabel"), detail: tn("showImport.groups", other.groups.length), count: other.groups.length, get: () => groups, set: (v) => (groups = v) },
    { key: "presets", label: t("showImport.presetsLabel"), detail: tn(scenes ? "showImport.presetsNeeded" : "showImport.presets", other.presets.length), count: other.presets.length, get: () => presets, set: (v) => (presets = v), locked: scenes },
    { key: "effects", label: t("showImport.effectsLabel"), detail: tn(scenes ? "showImport.effectsNeeded" : "showImport.effects", other.effects?.length ?? 0), count: other.effects?.length ?? 0, get: () => effects, set: (v) => (effects = v), locked: scenes },
    { key: "scenes", label: t("showImport.scenesLabel"), detail: tn(needed ? "showImport.scenesNeeded" : "showImport.scenes", other.scenes.length), count: other.scenes.length, get: () => scenes, set: (v) => (scenes = v), locked: needed },
    { key: "cues", label: t("showImport.cuesLabel"), detail: tn("showImport.cues", other.cues.length), count: other.cues.length, get: () => cues, set: (v) => (cues = v) },
    { key: "macros", label: t("showImport.macrosLabel"), detail: tn("showImport.macros", other.macros.length), count: other.macros.length, get: () => macros, set: (v) => (macros = v) },
    { key: "midi", label: t("showImport.midiLabel"), detail: tn("showImport.midi", other.midi.mappings.length), count: other.midi.mappings.length, get: () => midi, set: (v) => (midi = v) },
    { key: "proPresenter", label: t("showImport.proPresenterLabel"), detail: tn("showImport.proPresenter", other.proPresenter.rules.length), count: other.proPresenter.rules.length, get: () => followed, set: (v) => (followed = v) },
  ]);

  /** What comes in, for the tools that are switched off on this Mac. */
  const coming = $derived({ presets: presets ? other.presets : [], effects: effects ? other.effects : [], macros: macros ? other.macros : [] });
  let off = $state<InShow[]>([]);

  let way = $state<MergeWay>("replace");
  /** With nothing here yet there is nothing to ask. */
  const here = $derived(hasContent(app.show));

  /** The show with the ticked parts of the other one in it. */
  const signs = repeatable();
  const merged = (show: Show) => {
    const current = structuredClone(show);
    const from = $state.snapshot(other) as Show;
    const kept = new Map(current.fixtures.map((f) => [f.id, f]));
    const used = new Set(from.fixtures.map((f) => f.profile));
    const fixtures = from.fixtures.map((f, n) => {
      if (places) return f;
      const before = kept.get(f.id);
      return { ...f, ...(before ? { x: before.x, y: before.y, high: before.high, copies: before.copies } : { ...spot(n), high: undefined, copies: [] }) };
    });
    if (!lights && places) {
      const place = new Map(from.fixtures.map((f) => [f.id, f]));
      current.fixtures = current.fixtures.map((f) => {
        const p = place.get(f.id);
        return p ? { ...f, x: p.x, y: p.y, high: p.high, copies: p.copies } : f;
      });
    }
    return merge(current, {
      ...(lights ? { profiles: from.profiles.filter((p) => used.has(p.id)), fixtures } : { knownLights: from.fixtures }),
      ...(stage ? { stage: from.stage, front: from.front } : {}),
      ...(groups ? { groups: from.groups } : {}),
      ...(presets ? { presets: from.presets } : {}),
      ...(effects ? { effects: from.effects ?? [] } : {}),
      ...(scenes ? { scenes: from.scenes } : {}),
      ...(cues ? { cues: from.cues } : {}),
      ...(macros ? { macros: from.macros } : {}),
      ...(midi ? { midi: from.midi.mappings } : {}),
      ...(followed ? { rules: from.proPresenter.rules } : {}),
    }, here ? way : "replace", signs());
  };
  const result = $derived(merged($state.snapshot(app.show) as Show));
  // Lights the chosen parts use that would not be in the show.
  const missing = $derived(result.missing);

  async function make() {
    // Into an empty show it becomes a new one, without a file.
    const file = hasContent(app.show) ? app.status.file.path : null;
    if (await app.bringIn((show) => merged(show).show, name)) { bring(coming, off, app.show, file); onclose(); }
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
  <ImportUses show={coming} bind:off />
  {#if here}<MergeChoice bind:way {result} />{/if}
  {#if missing.length && usesLights}
    <p class="warn small">{#each pieces(missing.length === 1 ? "showImport.missingOne" : "showImport.missingMany", { count: missing.length }) as p}{#if p.slot === "lights"}<b>{t("showImport.lightsName")}</b>{:else}{p.text}{/if}{/each}</p>
  {/if}
  <p class="muted small">{t("showImport.neverBrought")}</p>
  <p class="muted small">{#each pieces("showImport.backup") as p}{#if p.slot === "newShow"}<b>{t("showImport.menuNewShow")}</b>{:else if p.slot === "saveAs"}<b>{t("showImport.menuSaveAs")}</b>{:else}{p.text}{/if}{/each}</p>
</Modal>

<style>
  .choices { display: grid; gap: 8px; margin: 8px 0 12px; }
  .choices label { display: flex; gap: 10px; align-items: flex-start; line-height: 1.35; }
  .choices input { flex: none; margin-top: 3px; }
  .warn { color: var(--accent); }
</style>
