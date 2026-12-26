<script lang="ts" module>
  import type { EffectKind } from "./api";

  /** The six kinds, in the order shown. Each has a name, `effect.<kind>`, and what it does in plain words, `effect.<kind>Says`. */
  export const KINDS: EffectKind[] = ["rainbow", "chase", "pulse", "flicker", "strobe", "circle"];
</script>

<script lang="ts">
  // Make or change an effect: what it does, on which lights, how fast and how strong. An effect runs while a scene that
  // lists it is on; "Make a button for it" gives it a scene of its own that layers on top of whatever is on.
  import type { Effect, Target } from "./api";
  import { PALETTE, app, newId } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { untrack } from "svelte";
  import { t, tn, pieces, message } from "./i18n.svelte";

  let { effect, onclose }: { effect?: Effect; onclose: () => void } = $props();

  // The dialog starts from the effect as it was when opened, and edits a copy until Save.
  const fresh = untrack(() => !effect);
  const start: Effect = untrack(() => effect
    ? $state.snapshot(effect)
    : { id: "", name: "", color: PALETTE[4], kind: "rainbow", target: "all", speed: 8, spread: 1, depth: 0.6 });
  let name = $state(start.name);
  let kind = $state<EffectKind>(start.kind);
  let speed = $state(start.speed);
  let spread = $state(start.spread);
  let depth = $state(start.depth);
  /** Follows the tempo (Tap): one cycle every this many beats; 0 for a fixed cycle time. */
  let beats = $state(start.beats ?? 0);
  let color = $state(start.color);
  /** "all", "house", "group:<id>", "fixture:<id>", or "selected" (the lights picked on Stage, kept as a new group). */
  let lights = $state(typeof start.target === "string" ? start.target : "group" in start.target ? `group:${start.target.group}` : `fixture:${start.target.fixture}`);
  let button = $state(fresh);

  const selected = $derived(app.selected.filter((id) => app.show.fixtures.some((f) => f.id === id)));
  const groups = $derived(app.show.groups);
  const strobe = $derived(kind === "strobe");
  const gentle = $derived(app.show.gentleFlashing ?? false);
  /** Seconds, as it will run: a gentle show slows what is too fast (the engine's effects.rs). */
  const cycle = $derived(Math.max(speed, !gentle || kind === "circle" ? 0.1 : kind === "flicker" ? 8 / 3 : 1 / 3));
  const flashes = $derived(1 / cycle);

  let busy = $state(false);
  let error = $state("");

  async function save() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const label = name.trim() || t(`effect.${kind}`);
      const id = effect?.id ?? newId(label);
      let target: Target = lights === "house" ? "house" : "all";
      let group: { id: string; name: string; fixtures: string[] } | undefined;
      if (lights === "selected") {
        group = { id: newId(t("effect.groupName", { name: label })), name: t("effect.groupName", { name: label }), fixtures: [...selected] };
        target = { group: group.id };
      } else if (lights.startsWith("group:")) target = { group: lights.slice(6) };
      else if (lights.startsWith("fixture:")) target = { fixture: lights.slice(8) };
      const next: Effect = { id, name: label, color, kind, target, speed: Math.max(0.1, speed), spread, depth, beats: beats > 0 ? beats : null };
      const done = await app.edit((s) => {
        s.effects ??= [];
        const at = s.effects.findIndex((e) => e.id === id);
        if (at < 0) s.effects.push(next);
        else s.effects[at] = next;
        if (group) s.groups.push(group);
        if (fresh && button) {
          s.scenes.push({ id: newId(label), name: label, color, fade: 1, fadeOut: null, solo: false, presets: [], effects: [id], look: {} });
        }
      });
      if (done) onclose();
      else error = message(app.problem) || t("effect.notSaved");
    } catch (cause) {
      error = message(String(cause));
    } finally {
      busy = false;
    }
  }

  function remove() {
    const id = effect!.id;
    app.edit((s) => {
      s.effects = (s.effects ?? []).filter((e) => e.id !== id);
      for (const scene of s.scenes) scene.effects = (scene.effects ?? []).filter((x) => x !== id);
    });
    onclose();
  }
</script>

<Modal title={fresh ? t("effect.new") : t("effect.change", { name: effect?.name ?? "" })} submit={fresh ? t("effect.makeIt") : t("effect.save")} width={560} disabled={busy} {busy} onclose={() => { if (!busy) onclose(); }} onsubmit={save}>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if busy}<p role="status">{t("effect.saving")}</p>{/if}
  <fieldset disabled={busy}>
    <label class="field">{t("effect.name")} <input bind:value={name} placeholder={t(`effect.${kind}`)} maxlength="40" /></label>

    <div class="kinds" role="radiogroup" aria-label={t("effect.whatItDoes")}>
      {#each KINDS as k (k)}
        <button type="button" role="radio" aria-checked={kind === k} class={{ on: kind === k }} onclick={() => ((kind = k), k === "strobe" && speed > 1 && (speed = 0.25))}>
          <span class="preview {k}" aria-hidden="true">
            {#each [0, 1, 2, 3, 4] as dot}<i style:--dot={dot}></i>{/each}
          </span>
          <b>{t(`effect.${k}`)}</b><span>{t(`effect.${k}Says`)}</span>
        </button>
      {/each}
    </div>

    <label class="field">{t("effect.lights")}
      <select bind:value={lights}>
        <option value="all">{t("effect.allLights")}</option>
        {#if lights === "house" || app.show.fixtures.some((f) => f.house)}<option value="house">{t("action.houseLights")}</option>{/if}
        {#each groups as g (g.id)}<option value="group:{g.id}">{g.name} ({g.fixtures.length})</option>{/each}
        {#if selected.length}<option value="selected">{tn("effect.selectedLights", selected.length)}</option>{/if}
        {#if lights.startsWith("fixture:")}<option value={lights}>{app.show.fixtures.find((f) => `fixture:${f.id}` === lights)?.name ?? t("effect.oneLight")}</option>{/if}
      </select>
    </label>

    <label class="field">{t("effect.timing")}
      <select bind:value={beats}>
        <option value={0}>{t("effect.ownTime")}</option>
        {#each [0.5, 1, 2, 4, 8, 16, 32] as b (b)}<option value={b}>{t("effect.everyBeats", { beats: b === 0.5 ? "½" : String(b) })}</option>{/each}
      </select>
      {#if beats > 0}<span class="muted small">{t("effect.followHelp")}</span>{/if}
    </label>
    {#if !beats}
    <label class="field"><span>{#each pieces(strobe ? "effect.cycleTimeStrobe" : "effect.cycleTime", { flashes: flashes.toFixed(1) }) as p}{#if p.slot === "time"}<b>{cycle.toFixed(cycle < 1 ? 2 : 1)} s</b>{:else}{p.text}{/if}{/each}</span>
      <input type="range" min={strobe ? 0.1 : 0.5} max="30" step="0.05" bind:value={speed} />
      <span class="ends"><span>{t("effect.faster")}</span><span>{t("effect.slower")}</span></span>
    </label>
    {/if}
    <div class="pair">
      <label class="field"><span>{#each pieces("effect.spread") as p}{#if p.slot === "value"}<b>{Math.round(spread * 100)}%</b>{:else}{p.text}{/if}{/each}</span>
        <input type="range" min="0" max="1" step="0.05" bind:value={spread} />
        <span class="muted small">{t("effect.spreadHelp")}</span>
      </label>
      <label class="field"><span>{#each pieces("effect.strength") as p}{#if p.slot === "value"}<b>{Math.round(depth * 100)}%</b>{:else}{p.text}{/if}{/each}</span>
        <input type="range" min="0" max="1" step="0.05" bind:value={depth} />
        <span class="muted small">{t("effect.strengthHelp")}</span>
      </label>
    </div>

    <div class="row colors" role="group" aria-label={t("effect.chipColor")}>
      <span class="muted small">{t("effect.chipColor")}</span>
      {#each PALETTE as c (c)}<button type="button" class={["swatch", { on: color === c }]} style:background={c} aria-label={t("effect.colorName", { color: c })} aria-pressed={color === c} onclick={() => (color = c)}></button>{/each}
    </div>

    {#if strobe}
      <p class="warn">{t("effect.strobeWarning")}</p>
    {/if}
    {#if strobe || gentle}
      <label class="gentle"><input type="checkbox" checked={gentle} onchange={(e) => { const on = e.currentTarget.checked; void app.edit((s) => { s.gentleFlashing = on || undefined; }); }} />
        <span><b>{t("effect.gentle")}</b><br /><span class="muted small">{t("effect.gentleHelp")}</span></span></label>
    {/if}
    {#if fresh}
      <label class="row small"><input type="checkbox" bind:checked={button} /> <span>{t("effect.makeButton")}</span></label>
    {:else}
      <button type="button" class="quiet delete" onclick={remove}>{t("effect.delete")}</button>
    {/if}
    <p class="muted small">{t("effect.footer")}</p>
  </fieldset>
</Modal>

<style>
  fieldset { border: 0; padding: 0; margin: 0; min-width: 0; display: grid; gap: 14px; }
  .ends { display: flex; justify-content: space-between; font-size: 12px; color: var(--muted); }
  .field { display: grid; gap: 6px; }
  .kinds { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .kinds button { display: grid; gap: 3px; text-align: left; padding: 8px 10px; min-height: 58px; }
  .kinds button span { color: var(--muted); font-size: 12px; font-weight: 400; }
  .kinds button.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .colors { gap: 6px; align-items: center; flex-wrap: wrap; }
  .swatch { width: 22px; height: 22px; min-height: 0; padding: 0; border-radius: 50%; border: 2px solid transparent; }
  .swatch.on { border-color: #fff; }
  .gentle { display: flex; gap: 8px; align-items: start; }
  .warn { margin: 0; color: var(--accent); font-size: 13px; }
  .delete { justify-self: start; color: #ff8a80; }
  .kinds { gap: 8px; }
  .kinds button { padding: 10px; }
  .preview { height: 26px; display: flex; align-items: center; justify-content: center; gap: 9px; overflow: hidden; border-radius: 4px; background: #101720; }
  .preview i { display: block; width: 8px; height: 8px; flex: none; border-radius: 50%; background: #ffb84d; opacity: 0.75; }
  .rainbow i { background: hsl(calc(var(--dot) * 65) 75% 65%); animation: rainbow 6s linear infinite; }
  .chase i { animation: breathe 2.5s ease-in-out infinite; animation-delay: calc(var(--dot) * -0.5s); }
  .pulse i { animation: breathe 4s ease-in-out infinite; }
  .flicker i { animation: shimmer 3s ease-in-out infinite; animation-delay: calc(var(--dot) * -0.6s); }
  /* A small, low-contrast demonstration at one flash per two seconds. */
  .strobe i { animation: slow-flash 2s steps(1, end) infinite; }
  .circle { position: relative; }
  .circle::before { content: ''; width: 18px; height: 18px; border: 1px solid #60728b; border-radius: 50%; }
  .circle i { position: absolute; width: 5px; height: 5px; transform: rotate(calc(var(--dot) * 72deg)) translateX(9px); animation: orbit 5s linear infinite; }
  @keyframes rainbow { to { filter: hue-rotate(360deg); } }
  @keyframes breathe { 0%, 100% { opacity: 0.3; } 50% { opacity: 0.95; } }
  @keyframes shimmer { 0%, 100% { opacity: 0.55; } 25%, 65% { opacity: 0.85; } 45%, 80% { opacity: 0.65; } }
  @keyframes slow-flash { 0%, 30% { opacity: 0.4; } 15% { opacity: 0.85; } }
  @keyframes orbit { to { transform: rotate(calc(var(--dot) * 72deg + 360deg)) translateX(9px); } }
  @media (prefers-reduced-motion: reduce) { .preview i { animation: none; } }
</style>
