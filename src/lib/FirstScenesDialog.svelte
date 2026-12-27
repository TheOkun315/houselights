<script lang="ts">
  // Live > Make first scenes…: a set of scenes for an ordinary service, made from the lights in Patch, for a show that has none.
  // Only pictures until they are added; they are ordinary scenes after that.
  import { untrack } from "svelte";
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { t, tn } from "./i18n.svelte";
  import Modal from "./Modal.svelte";
  import StageView from "./StageView.svelte";

  let { onclose }: { onclose: () => void } = $props();

  type Moment = (typeof api.MOMENTS)[number];
  const noCues = !app.show.cues.length;
  const noSafe = !app.show.safeLook;
  let chosen = $state<Moment[]>([...api.MOMENTS]);
  let at = $state<Moment>("worship");
  /** Null until somebody says otherwise: the engine's guess. */
  let speaker = $state.raw<string[] | null>(null);
  let cues = $state(noCues);
  let safe = $state(noSafe);
  let made = $state.raw<Awaited<ReturnType<typeof api.firstScenes>>>();
  let busy = $state(false);
  /** `made` is for the lights ticked now. */
  let fresh = $state(false);

  const wanted = api.MOMENTS.map((moment) => ({ moment, name: t(`first.${moment}`) }));
  $effect(() => {
    const lights = speaker;
    let mine = true;
    fresh = false;
    void untrack(() => app.attempt(() => api.firstScenes(wanted, lights))).then((found) => { if (found && mine) { made = found; fresh = true; } });
    return () => (mine = false);
  });
  const stage = $derived(app.show.fixtures.filter((f) => made?.stage.includes(f.id)));
  const mine = $derived(speaker ?? made?.speaker ?? []);
  const index = $derived(api.MOMENTS.indexOf(at));
  const label = (f: api.Fixture) => (f.description ? `${f.name} · ${f.description}` : f.name);

  async function add() {
    if (!fresh || busy) return;
    busy = true;
    // Made anew: the lights in Patch may have changed while this was open.
    const now = await app.attempt(() => api.firstScenes(wanted, speaker));
    if (!now) return void (busy = false);
    const scenes = now.scenes.filter((_, i) => chosen.includes(api.MOMENTS[i]));
    const message = chosen.includes("message") ? now.scenes[api.MOMENTS.indexOf("message")].id : null;
    const done = await app.edit((s) => {
      s.scenes.push(...scenes);
      if (cues && !s.cues.length) s.cues = scenes.map((scene) => ({ id: `cue-${scene.id}`, name: scene.name, scene: scene.id, fade: null, follow: null }));
      if (safe && message && !s.safeLook) s.safeLook = message;
    });
    busy = false;
    if (!done) return;
    app.say(tn("first.added", scenes.length));
    onclose();
  }
</script>

<Modal title={t("first.title")} width={860} submit={tn("first.add", chosen.length)} disabled={!fresh || !chosen.length || busy} {busy} {onclose} onsubmit={add}>
  {#snippet choices()}{/snippet}
  <p class="muted">{t("first.intro")}</p>
  <div class="set">
    <ul>
      {#each api.MOMENTS as moment, i (moment)}
        <li class={{ here: at === moment }}>
          <input type="checkbox" aria-label={wanted[i].name} checked={chosen.includes(moment)} onchange={() => { at = moment; chosen = api.MOMENTS.filter((m) => (m === moment) !== chosen.includes(m)); }} />
          <button type="button" class="quiet" aria-pressed={at === moment} onclick={() => (at = moment)}><i style:background={made?.scenes[i].color}></i><span><b>{wanted[i].name}</b><small>{t(`first.${moment}Is`)}</small></span></button>
        </li>
      {/each}
    </ul>
    <div class="picture">{#if made}<StageView height={250} only preview={{ name: wanted[index].name, lights: made.looks[index] }} />{/if}</div>
  </div>
  <fieldset>
    <legend>{t("first.speaker")}</legend>
    <div class="lights">
      {#each stage as f (f.id)}
        <label title={label(f)}><input type="checkbox" checked={mine.includes(f.id)} onchange={(e) => { speaker = e.currentTarget.checked ? [...mine, f.id] : mine.filter((id) => id !== f.id); at = "message"; }} /><span>{label(f)}</span></label>
      {/each}
    </div>
    <p class="muted small">{t(mine.length ? "first.speakerHint" : "first.speakerNone")}</p>
  </fieldset>
  {#if noCues || noSafe}
    <div class="also">
      {#if noCues}<label><input type="checkbox" bind:checked={cues} /> {t("first.cues")}</label>{/if}
      {#if noSafe}<label><input type="checkbox" bind:checked={safe} disabled={!chosen.includes("message")} /> {t("first.safe")}</label>{/if}
    </div>
  {/if}
</Modal>

<style>
  p { margin: 0; }
  .set { display: grid; grid-template-columns: 300px minmax(0, 1fr); gap: 16px; align-items: start; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  li { display: flex; align-items: center; gap: 6px; padding-left: 8px; border-radius: 8px; }
  li.here { background: var(--raised); }
  li button { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: 48px; text-align: left; }
  li i { flex: none; width: 12px; height: 12px; border-radius: 3px; }
  li b { display: block; color: var(--text); font-weight: 600; }
  li small { display: block; line-height: 1.3; }
  .picture { min-height: 250px; }
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
  legend { padding: 0 0 6px; font-weight: 600; }
  .lights { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 2px 14px; max-height: 150px; margin-bottom: 6px; overflow-y: auto; }
  label { display: flex; align-items: center; gap: 8px; min-width: 0; min-height: 26px; }
  label span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .also { display: grid; gap: 2px; }
</style>
