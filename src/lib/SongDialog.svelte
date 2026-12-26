<script lang="ts">
  import * as api from "./api";
  import type { EffectKind, SongAnalysis } from "./api";
  import { app } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { message, t, tn } from "./i18n.svelte";

  // "Light show from a song" (Sam, 23 Dec): pick a song, the lights, colours and effects (and a haze machine, if the
  // show has one); HouseLights listens to the song and makes scenes and one macro that follows it. The macro is
  // pressed when the song starts. Everything made can be changed or deleted afterwards like anything else.
  let { onclose }: { onclose: () => void } = $props();

  let analysis = $state<SongAnalysis | null>(null);
  let name = $state("");
  let listening = $state(false);
  let making = $state(false);
  let problem = $state("");

  const isLight = (id: string) => (app.profile(id)?.channels ?? []).some((c) => ["dimmer", "red", "green", "blue", "white", "warmWhite", "coldWhite", "amber", "switch"].includes(c.role));
  const makesHaze = (id: string) => (app.profile(id)?.channels ?? []).some((c) => c.role === "fog");
  const lights = $derived(app.show.fixtures.filter((f) => isLight(f.profile) && !makesHaze(f.profile)));
  const hazers = $derived(app.show.fixtures.filter((f) => makesHaze(f.profile)));

  let chosen = $state<string[]>([]);
  // Stage colours that read well together; the first picked leads, the next ones take turns.
  const COLORS = ["#1f4bff", "#00b3ff", "#7a2cff", "#ff2ca8", "#ff2020", "#ff7a00", "#ffc04d", "#ffe6c4", "#ffffff", "#20d070"];
  let colors = $state<string[]>(["#1f4bff", "#ffc04d"]);
  const KINDS: EffectKind[] = ["pulse", "chase", "rainbow", "flicker", "circle", "strobe"];
  let effects = $state<EffectKind[]>(["pulse", "chase"]);
  let hazer = $state("");
  let haze = $state(60);

  // The stage lights at first (unticking is quicker than ticking); house lights only when ticked.
  let started = false;
  $effect(() => {
    if (!started && lights.length) {
      started = true;
      const stage = lights.filter((f) => !f.house);
      chosen = (stage.length ? stage : lights).map((f) => f.id);
    }
  });

  // Two more ways to give it the music (Sam, 23 Dec): a link straight to an audio file, or listening through a
  // microphone or sound input while the song plays from anywhere (a browser, a phone, the band).
  let mode = $state<"" | "link" | "listen">("");
  let link = $state("");
  let inputs = $state<string[]>([]);
  let input = $state("");
  let recording = $state(false);
  let starting = $state(false);
  let closed = false;
  let heardFor = $state(0);
  let level = $state(0);
  let timer: ReturnType<typeof setInterval> | undefined;

  function heard(result: { name: string; analysis: SongAnalysis }) {
    analysis = result.analysis;
    if (!name.trim() && result.name) name = result.name;
    mode = "";
  }

  async function fetchLink() {
    listening = true;
    problem = "";
    try {
      heard(await api.songListenLink(link.trim()));
    } catch (e) {
      problem = message(String(e));
    } finally {
      listening = false;
    }
  }

  async function openListen() {
    mode = mode === "listen" ? "" : "listen";
    if (mode === "listen" && !inputs.length) {
      inputs = await api.songInputs();
      input ||= localStorage.getItem(api.INPUT_KEY) ?? inputs[0] ?? "";
    }
  }

  async function startListening() {
    problem = "";
    starting = true;
    try {
      await api.songListenStart(input || null);
      // Closed while macOS was asking for the microphone: the close already cancelled it.
      if (closed) return;
      recording = true;
      heardFor = 0;
      timer = setInterval(async () => {
        const now = await api.songListenProgress();
        if (now) [heardFor, level] = now;
      }, 250);
    } catch (e) {
      if (!closed) problem = message(String(e));
    } finally {
      starting = false;
    }
  }

  async function stopListening() {
    clearInterval(timer);
    recording = false;
    listening = true;
    try {
      heard(await api.songListenStop());
    } catch (e) {
      problem = message(String(e));
    } finally {
      listening = false;
    }
  }

  function close() {
    closed = true;
    clearInterval(timer);
    if (recording || starting) api.songListenCancel();
    onclose();
  }

  async function listen() {
    listening = true;
    problem = "";
    try {
      const heard = await api.songListen();
      if (heard) {
        analysis = heard.analysis;
        if (!name.trim()) name = heard.name;
      }
    } catch (e) {
      problem = message(String(e));
    } finally {
      listening = false;
    }
  }

  const toggle = <T,>(list: T[], item: T) => (list.includes(item) ? list.filter((x) => x !== item) : [...list, item]);
  const pickColor = (c: string) => (colors = colors.includes(c) ? colors.filter((x) => x !== c) : colors.length < 4 ? [...colors, c] : colors);
  const groupOn = (fixtures: string[]) => fixtures.length > 0 && fixtures.every((id) => chosen.includes(id));
  function toggleGroup(fixtures: string[]) {
    const usable = fixtures.filter((id) => lights.some((f) => f.id === id));
    chosen = groupOn(usable) ? chosen.filter((id) => !usable.includes(id)) : [...new Set([...chosen, ...usable])];
  }

  const minutes = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
  const parts = $derived(analysis ? analysis.sections.length : 0);
  const ready = $derived(!!analysis && chosen.length > 0 && colors.length > 0 && !making);

  async function make() {
    if (!analysis) return;
    making = true;
    problem = "";
    try {
      const made = await api.songMake($state.snapshot(analysis), {
        name: name.trim(),
        lights: $state.snapshot(chosen),
        colors: $state.snapshot(colors),
        effects: $state.snapshot(effects),
        haze: hazer ? { light: hazer, amount: haze / 100 } : null,
      });
      const ok = await app.edit((s) => {
        s.groups.push(made.group);
        s.effects = [...(s.effects ?? []), ...made.effects];
        s.scenes.push(...made.scenes);
        s.macros.push(made.macro);
      });
      if (ok) onclose();
    } catch (e) {
      problem = message(String(e));
    } finally {
      making = false;
    }
  }
</script>

<Modal title={t("song.title")} width={680} submit={t("song.make")} disabled={!ready || recording} busy={making} onclose={close} onsubmit={make}>
  <p>{t("song.intro")}</p>

  <div class="row">
    <button type="button" class={{ primary: !analysis && !mode }} disabled={listening || recording} onclick={listen}>{listening ? t("song.listening") : analysis ? t("song.another") : t("song.choose")}</button>
    <button type="button" class={{ on: mode === "link" }} disabled={listening || recording} onclick={() => (mode = mode === "link" ? "" : "link")}>{t("song.fromLink")}</button>
    <button type="button" class={{ on: mode === "listen" }} disabled={listening || recording} onclick={openListen}>{t("song.listenLive")}</button>
    {#if analysis}
      <span>{t("song.heard", { minutes: minutes(analysis.seconds), bpm: Math.round(analysis.bpm), parts: tn("song.parts", parts) })}</span>
    {/if}
  </div>
  {#if mode === "link"}
    <div class="row">
      <!-- Enter gets the song rather than making the show (the dialog is itself a form). -->
      <input class="grow" type="url" placeholder="https://…/song.mp3" aria-label={t("song.link")} bind:value={link}
        onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); if (link.trim() && !listening) fetchLink(); } }} />
      <button type="button" disabled={!link.trim() || listening} onclick={fetchLink}>{t("song.fetch")}</button>
    </div>
    <p class="muted small">{t("song.linkHelp")}</p>
  {:else if mode === "listen"}
    {#if recording}
      <div class="row">
        <span class="rec">● {t("song.listeningFor", { time: minutes(heardFor) })}</span>
        <span class="meter" aria-hidden="true"><span style:width="{Math.min(100, Math.sqrt(level) * 140)}%"></span></span>
        <button type="button" class="primary" onclick={stopListening}>{t("song.stopListening")}</button>
      </div>
    {:else}
      <div class="row">
        {#if inputs.length > 1}<select aria-label={t("song.input")} bind:value={input} onchange={() => localStorage.setItem(api.INPUT_KEY, input)}>{#each inputs as i (i)}<option value={i}>{i}</option>{/each}</select>{/if}
        <button type="button" class="primary" disabled={listening || starting} onclick={startListening}>{t("song.startListening")}</button>
      </div>
    {/if}
    <p class="muted small">{t("song.listenHelp")}</p>
  {/if}
  {#if analysis}
    <div class="bar" aria-hidden="true">
      {#each analysis.sections as s, i (i)}<span class={s.level} style:flex-grow={s.end - s.start}></span>{/each}
    </div>
    <p class="muted small">{t("song.barKey")}</p>

    <label class="field">{t("song.name")}<input bind:value={name} maxlength="40" /></label>

    <h3>{t("song.lights")}</h3>
    {#if app.show.groups.length}
      <div class="chips">
        {#each app.show.groups as g (g.id)}
          {const usable = $derived(g.fixtures.filter((id) => lights.some((f) => f.id === id)))}
          {#if usable.length}<button type="button" aria-pressed={groupOn(usable)} class={["chip", { on: groupOn(usable) }]} onclick={() => toggleGroup(usable)}>{g.name}</button>{/if}
        {/each}
        <button type="button" class="chip quiet" onclick={() => (chosen = chosen.length === lights.length ? [] : lights.map((f) => f.id))}>{chosen.length === lights.length ? t("song.none") : t("song.all")}</button>
      </div>
    {/if}
    <div class="pick-lights">
      {#each lights as f (f.id)}
        <label><input type="checkbox" checked={chosen.includes(f.id)} onchange={() => (chosen = toggle(chosen, f.id))} /> {f.name}</label>
      {:else}
        <p class="muted">{t("song.noLights")}</p>
      {/each}
    </div>

    <h3>{t("song.colors")}</h3>
    <div class="swatches">
      {#each COLORS as c (c)}
        {const n = $derived(colors.indexOf(c))}
        <button type="button" class={["swatch", { on: n >= 0 }]} style:--c={c} aria-pressed={n >= 0} aria-label={c} onclick={() => pickColor(c)}>{n >= 0 ? n + 1 : ""}</button>
      {/each}
      {#each colors.filter((c) => !COLORS.includes(c)) as c (c)}
        <button type="button" class="extra" style:--c={c} aria-label={c} onclick={() => pickColor(c)}>{colors.indexOf(c) + 1}</button>
      {/each}
      <label class="custom" title={t("song.otherColor")}>+<input type="color" aria-label={t("song.otherColor")} onchange={(e) => pickColor(e.currentTarget.value)} /></label>
    </div>
    <p class="muted small">{t("song.colorsHelp")}</p>

    <h3>{t("song.effects")}</h3>
    <div class="chips">
      {#each KINDS as k (k)}
        <button type="button" class={["chip", { on: effects.includes(k) }]} aria-pressed={effects.includes(k)} onclick={() => (effects = toggle(effects, k))}>{t(`effect.${k}`)}</button>
      {/each}
    </div>
    <p class="muted small">{effects.includes("strobe") ? t("song.strobeWarning") : t("song.effectsHelp")}</p>

    {#if hazers.length}
      <h3>{t("song.haze")}</h3>
      <div class="row">
        <select bind:value={hazer} aria-label={t("song.haze")}>
          <option value="">{t("song.noHaze")}</option>
          {#each hazers as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
        </select>
        {#if hazer}<input type="range" min="10" max="100" step="5" bind:value={haze} aria-label={t("song.hazeAmount")} /><span>{haze}%</span>{/if}
      </div>
      {#if hazer}<p class="muted small">{t("song.hazeHelp")}</p>{/if}
    {/if}

    <p class="muted small">{t("song.after")}</p>
  {/if}
  {#if problem}<p class="warn">{problem}</p>{/if}
</Modal>

<style>
  .grow { flex: 1; min-width: 0; }
  button.on { border-color: var(--accent); }
  .rec { color: #ff6b6b; font-variant-numeric: tabular-nums; }
  .meter { flex: 1; height: 8px; border-radius: 4px; background: var(--raised, #292e36); overflow: hidden; }
  .meter span { display: block; height: 100%; background: var(--good, #4ccb8a); transition: width 0.2s; }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin: 6px 0; }
  h3 { font-size: 13px; margin: 14px 0 6px; }
  .field { display: grid; gap: 4px; margin-top: 10px; }
  .bar { display: flex; height: 10px; border-radius: 5px; overflow: hidden; margin: 8px 0 2px; gap: 1px; }
  .bar .quiet { background: #3a4a7a; }
  .bar .medium { background: #7d6bd6; }
  .bar .loud { background: #ffb84d; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .chip { padding: 4px 10px; border-radius: 14px; }
  .chip.on { background: var(--accent); color: #211709; border-color: var(--accent); }
  .pick-lights { flex: none; min-height: 90px; display: grid; grid-auto-rows: 24px; align-content: start; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 4px 12px; max-height: 150px; overflow: auto; margin-top: 8px; padding: 6px; border: 1px solid var(--line, #3c424c); border-radius: 8px; }
  .pick-lights label { display: flex; gap: 6px; align-items: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .swatches { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .swatch { width: 34px; height: 34px; border-radius: 50%; background: var(--c); border: 2px solid transparent; color: #000; font-weight: 700; padding: 0; text-shadow: 0 0 3px #fff; }
  .swatch.on { border-color: #fff; box-shadow: 0 0 0 2px var(--accent); }
  .custom { position: relative; width: 34px; height: 34px; border-radius: 50%; border: 2px dashed var(--muted, #8a93a0); display: grid; place-items: center; font-size: 18px; color: var(--muted, #8a93a0); cursor: pointer; }
  .custom:focus-within { outline: 2px solid var(--accent); outline-offset: 3px; }
  .custom input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  /* Colours picked with + that are not among the swatches. */
  .extra { width: 34px; height: 34px; border-radius: 50%; background: var(--c); border: 2px solid #fff; color: #000; font-weight: 700; text-shadow: 0 0 3px #fff; padding: 0; }
  .warn { color: var(--accent); }
</style>
