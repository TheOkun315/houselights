<script lang="ts">
  import * as api from "./api";
  import type { Scene } from "./api";
  import { PALETTE, app, newId } from "./app.svelte";
  import { features } from "./features.svelte";
  import Modal from "./Modal.svelte";
  import Swatches from "./Swatches.svelte";
  import { t, tn, pieces } from "./i18n.svelte";

  let { scene, empty = false, onclose }: {
    /** Scene to change. Without it, the current look is recorded as a new one. */
    scene?: Scene;
    /** Make a new scene from presets only, without recording the lights. */
    empty?: boolean;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const before = scene;
  let name = $state(before?.name ?? "");
  let color = $state(before?.color ?? PALETTE[app.show.scenes.length % PALETTE.length]);
  let fade = $state(before?.fade ?? 2);
  let fadeOut = $state(before?.fadeOut ?? null);
  // Carry on the way the other scenes work.
  let solo = $state(before?.solo ?? app.show.scenes.some((s) => s.solo));
  const some = app.selected.length > 0 && app.selected.length < app.show.fixtures.length;
  let lights = $state(some ? "selected" : "all");
  // svelte-ignore state_referenced_locally
  let presets = $state<string[]>(before?.presets ?? []);
  // svelte-ignore state_referenced_locally
  let effects = $state<string[]>(before?.effects ?? []);
  const effectOf = (id: string) => app.show.effects?.find((e) => e.id === id);
  const moreEffects = $derived((app.show.effects ?? []).filter((e) => !effects.includes(e.id)));
  const fromPresets = $derived(!!before || empty);
  const count = $derived(app.lightsOf({ ...(before ?? ({} as Scene)), presets, look: before?.look ?? {} }).length);
  const presetOf = (id: string) => app.show.presets.find((p) => p.id === id);

  async function save() {
    const details = { name: name.trim(), color, fade: fade || 0, fadeOut: fadeOut ?? null, solo };
    const chosen = $state.snapshot(presets), running = $state.snapshot(effects);
    const done = before
      ? await app.edit((s) => {
          const mine = s.scenes.find((x) => x.id === before.id)!;
          // A cue takes its scene's name when it is made, and goes along with a new one unless it was given its own.
          for (const cue of s.cues) if (cue.scene === mine.id && cue.name === mine.name) cue.name = details.name;
          Object.assign(mine, { ...details, presets: chosen, effects: running });
        })
      : empty
      ? await app.edit((s) => s.scenes.push({ id: newId(name), ...details, presets: chosen, effects: running, look: {} }))
      : await app.load(() =>
          api.recordScene({
            id: newId(name),
            ...details,
            fixtures: lights === "all" ? app.show.fixtures.map((f) => f.id) : [...app.selected],
          }, app.aside),
        );
    if (done) onclose();
  }
</script>

<Modal title={before ? t("scene.edit") : empty ? t("scene.new") : t("scene.record")} submit={before || empty ? t("scene.save") : t("scene.recordButton")} disabled={!name.trim()} {onclose} onsubmit={save}>
  <!-- svelte-ignore a11y_autofocus -->
  <label class="field"><span>{t("scene.name")}</span><input autofocus bind:value={name} placeholder={t("scene.namePlaceholder")} /></label>
  {#if fromPresets}
    {#if features.on("presets") || presets.length}
    <div class="field">
      <span>{t("scene.presets")}</span>
      {#if presets.length}
        <div class="row">
          {#each presets as id, i (id)}
            <span class="tag" style:--color={presetOf(id)?.color}>{presetOf(id)?.name}<button type="button" aria-label={t("scene.takeOut", { name: presetOf(id)?.name ?? "" })} onclick={() => presets.splice(i, 1)}>×</button></span>
          {/each}
        </div>
      {/if}
      {#if app.show.presets.some((p) => !presets.includes(p.id))}
        <select aria-label={t("scene.addPreset")} value="" onchange={(e) => { presets.push(e.currentTarget.value); e.currentTarget.value = ""; }}>
          <option value="" disabled>{t("scene.addPresetOption")}</option>
          {#each app.show.presets.filter((p) => !presets.includes(p.id)) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      {:else if !app.show.presets.length}
        <small class="muted">{#each pieces("scene.noPresets") as p}{#if p.slot === "savePreset"}<b>{t("scene.savePreset")}</b>{:else}{p.text}{/if}{/each}</small>
      {/if}
      {#if presets.length > 1}<small class="muted">{t("scene.laterWins")}</small>{/if}
    </div>
    {/if}
    {#if (features.on("macros") && app.show.effects?.length) || effects.length}
      <div class="field">
        <span>{t("live.effects")}</span>
        {#if effects.length}
          <div class="row">
            {#each effects as id, i (id)}
              <span class="tag" style:--color={effectOf(id)?.color}>✦ {effectOf(id)?.name}<button type="button" aria-label={t("scene.takeOut", { name: effectOf(id)?.name ?? "" })} onclick={() => effects.splice(i, 1)}>×</button></span>
            {/each}
          </div>
        {/if}
        {#if moreEffects.length}
          <select aria-label={t("scene.addEffect")} value="" onchange={(e) => { effects.push(e.currentTarget.value); e.currentTarget.value = ""; }}>
            <option value="" disabled>{t("scene.addEffect")}</option>
            {#each moreEffects as fx (fx.id)}<option value={fx.id}>{fx.name}</option>{/each}
          </select>
        {/if}
      </div>
    {/if}
    {#if before}
      <p class="muted">{tn("scene.controls", count)} {#each pieces("scene.adjust") as p}{#if p.slot === "updateScene"}<b>{t("scene.updateScene")}</b>{:else}{p.text}{/if}{/each}</p>
    {/if}
  {:else}
    <div class="field">
      <span>{t("scene.lightsControlled")}</span>
      <label class="row"><input type="radio" bind:group={lights} value="all" /> <span>{t("scene.allLights", { count: app.show.fixtures.length })}</span></label>
      <label class="row"><input type="radio" bind:group={lights} value="selected" disabled={!app.selected.length} /> <span>{t("scene.onlySelected", { count: app.selected.length })}</span></label>
    </div>
  {/if}
  <div class="field">
    <div class="fades">
      <label class="field"><span>{t("scene.fadeIn")}</span><input type="number" min="0" max="3600" step="any" bind:value={fade} /></label>
      <label class="field"><span>{t("scene.fadeOut")}</span><input type="number" min="0" max="3600" step="any" placeholder={t("scene.sameAsNext")} bind:value={fadeOut} /></label>
    </div>
    <small class="muted">{t("scene.fadeOutHelp")}</small>
  </div>
  <label class="row tick"><input type="checkbox" bind:checked={solo} /> {t("scene.solo")}</label>
  <div class="field"><span>{t("scene.buttonColor")}</span><Swatches bind:color /></div>
</Modal>

<style>
  .tick { flex-wrap: nowrap; align-items: start; }
  .tick input { flex: none; }
  .fades { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  input[type="radio"] { min-height: 0; accent-color: var(--accent); }
</style>
