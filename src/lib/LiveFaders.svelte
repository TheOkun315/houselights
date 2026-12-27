<script module lang="ts">
  /** Pushed in: these move together. Kept while other screens are open, and until LightUsher closes. */
  const links = $state<{ on: string[] }>({ on: [] });
</script>

<script lang="ts">
  // Faders on Live for the part of a service no scene decides: the house up for the talk, the speaker a little brighter.
  // House lights have one as soon as some are ticked in Patch; the stage and groups as chosen (Show::live_faders). The
  // engine keeps them all from jumping, and keeps the balance between a fader's lights.
  import * as api from "./api";
  import { together, type Levels } from "./faders";
  import { app, faderName, numberOf, percent, stream } from "./app.svelte";
  import { t } from "./i18n.svelte";

  type Fader = { id: string; name: string; hint: string; level: number };
  const faders = $derived.by(() => {
    const chosen = (app.live?.faders ?? []).map(([id, level]): Fader =>
      ({ id, level, name: faderName(id), hint: t(id === api.STAGE ? "live.stageFaderHint" : "live.faderHint") }));
    const house: Fader[] = app.live?.house == null ? [] : [{ id: "house", level: app.live.house, name: t("action.houseLights"), hint: t("live.houseHint") }];
    const stage = chosen.filter((f) => f.id === api.STAGE);
    return [...stage, ...house, ...chosen.filter((f) => f.id !== api.STAGE)];
  });
  let held: { id: string; levels: Levels; until: number } | undefined;
  let before: Levels = {};

  /** The one a hand is on stays where the hand has it, whatever older level the engine still reports. */
  let hand = $state<{ id: string; level: number }>();
  let letGo: ReturnType<typeof setTimeout> | undefined;

  const send = (id: string, level: number) => api.perform(id === "house" ? { do: "setIntensity", target: "house", level, fade: 0 } : { do: "moveFader", fader: id, level });
  function move(id: string, e: Event) {
    const to = (numberOf(e) ?? 0) / 100;
    clearTimeout(letGo);
    hand = { id, level: to };
    if (!links.on.includes(id)) return stream(`fader ${id}`, () => send(id, to));
    // Reckoned from where they were when this one was taken hold of, so that small steps do not wear their balance away.
    if (held?.id !== id || Date.now() > held.until) {
      const levels = Object.fromEntries(faders.filter((f) => links.on.includes(f.id)).map((f) => [f.id, f.level]));
      if (Object.values(levels).some((level) => level > 0)) before = levels;
      held = { id, levels, until: 0 };
    }
    held.until = Infinity;
    // In one go and the widest first: moving the stage moves the speaker's light too, which then gets its own level.
    const wide = (one: string) => (one === api.STAGE ? Infinity : (app.show.groups.find((g) => g.id === one)?.fixtures.length ?? 0));
    const moves = Object.entries(together(id, to, held.levels, before)).sort(([a], [b]) => (wide(b) > wide(a) ? 1 : wide(b) < wide(a) ? -1 : 0));
    stream("linked faders", async () => {
      for (const [one, level] of moves) await send(one, level);
    });
  }
  /** Let go of; the arrow keys do this at every step. */
  function release() {
    if (held) held.until = Date.now() + 1000;
    letGo = setTimeout(() => (hand = undefined), 600);
  }
  function link(id: string) {
    held = undefined;
    links.on = links.on.includes(id) ? links.on.filter((x) => x !== id) : [...links.on, id];
  }
</script>

{#if faders.length}
  <div class="faders">
    {#each faders as f (f.id)}
      {const on = $derived(links.on.includes(f.id))}
      {const level = $derived(hand?.id === f.id ? hand.level : f.level)}
      <div class="fader">
        {#if faders.length > 1}
          <button type="button" class={["link", { on }]} aria-pressed={on} aria-label={t("live.linkFader", { name: f.name })} title={t("live.linkHint")} onclick={() => link(f.id)}><i></i><b></b></button>
        {/if}
        <label title={f.hint}>
          <span>{f.name}</span>
          <input type="range" aria-label={f.name} min="0" max="100" value={Math.round(level * 100)} style:--fill={percent(level)} oninput={(e) => move(f.id, e)} onchange={release} />
          <output>{percent(level)}</output>
        </label>
      </div>
    {/each}
  </div>
{/if}

<style>
  .faders { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: 4px 28px; margin: 0 0 12px; }
  .fader { display: flex; align-items: center; gap: 10px; min-width: 0; }
  label { flex: 1; display: flex; align-items: center; gap: 12px; min-width: 0; color: var(--muted); }
  span { max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  input { flex: 1; min-width: 0; max-width: 420px; }
  output { width: 38px; font-size: var(--fs-label); font-weight: 600; font-variant-numeric: tabular-nums; color: var(--text); }
  /* A console's push button: it stays in, and the light above it is on. */
  .link { display: grid; justify-items: center; gap: 4px; padding: 4px 5px; min-height: 0; border: 0; background: none; }
  .link i { width: 6px; height: 6px; border-radius: 50%; background: #3a3f47; box-shadow: inset 0 1px 1px #000a; }
  .link b { width: 22px; height: 14px; border-radius: 4px; background: linear-gradient(#5b626d, #3b414a); box-shadow: 0 2px 0 #15181c, 0 3px 4px #0008, inset 0 1px 0 #ffffff30; }
  .link:hover b { background: linear-gradient(#69717d, #454c56); }
  .link.on i { background: var(--accent); box-shadow: 0 0 6px 1px var(--accent); }
  .link.on b { transform: translateY(2px); background: linear-gradient(#2c3138, #3a4049); box-shadow: inset 0 2px 3px #000b; }
</style>
