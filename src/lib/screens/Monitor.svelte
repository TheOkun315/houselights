<script lang="ts">
  import * as api from "../api";
  import { app, numberOf, percent, stream } from "../app.svelte";
  import ChannelLevels from "../ChannelLevels.svelte";
  import OutputPicker from "../OutputPicker.svelte";
  import { ready } from "../ready.svelte";
  import { locale, t } from "../i18n.svelte";

  let universe = $state(1);
  const universes = $derived([...new Set([1, ...app.show.fixtures.filter(f => f.address > 0).map(f => f.universe ?? 1)])].sort());
  $effect(() => { if (!universes.includes(universe)) universe = 1; });
  let channel = $state(1);
  let target = $state<number | null>(1);
  let patchedOnly = $state(false);

  const output = $derived(app.status.output);
  $effect(() => {
    void api.showChannels(true);
    return () => void api.showChannels(false);
  });
  const frame = $derived(app.levels[universe - 1] ?? []);
  /** The channels held for a test. By their numbers: the list comes anew twenty times a second, and all 512 cells would
   *  look at it again each time. */
  const heldChannels = $derived(Object.keys(app.live?.universeTests?.[universe - 1] ?? (universe === 1 ? app.live?.tests : {}) ?? {}).join());
  const tests = $derived(new Set(heldChannels.split(",").map(Number)));
  /** Where the test slider is held, until the channel's own level has caught up with it. */
  let held = $state<number>();
  const level = $derived(held ?? frame[channel - 1] ?? 0);
  const names = $derived.by(() => {
    const names: string[] = [];
    for (const f of app.show.fixtures) {
      if ((f.universe ?? 1) === universe && f.address) app.profile(f.profile)?.channels.forEach((c, i) => (names[f.address - 1 + i] = `${f.name}, ${c.name}`));
    }
    return names;
  });
  const visibleChannels = $derived(
    Array.from({ length: 512 }, (_, i) => i).filter((i) => !patchedOnly || names[i]),
  );
  function selectChannel(next: number) {
    if (patchedOnly && !names[next - 1]) patchedOnly = false;
    channel = next;
    target = next;
  }
  function goToChannel(e: SubmitEvent) {
    e.preventDefault();
    if (target !== null && Number.isInteger(target) && target >= 1 && target <= 512) selectChannel(target);
  }
  const test = (value: number | null) => {
    const target = channel;
    const selectedUniverse = universe;
    stream(`test ${selectedUniverse}.${target}`, () => api.testChannel(target, value, selectedUniverse));
  };
</script>

<div class="layout">
  <section class="panel row setup" aria-label={t("monitor.outputSetup")}>
    <h2>{t("monitor.outputSetup")}</h2>
    <fieldset disabled={app.locked}><OutputPicker /></fieldset>
    <button class="ready" onclick={() => (ready.open = true)}>{t("monitor.readyButton")}</button>
    <button class="quiet" title={t("monitor.serviceLogHint")} onclick={() => void api.openServiceLog().catch(() => {})}>{t("monitor.serviceLog")}</button>
    <button class="quiet" title={t("monitor.reportHint")} onclick={() => app.attempt(api.saveReport)}>{t("monitor.report")}</button>
  </section>

  <section class="panel row activity" aria-label={t("monitor.outputActivity")}>
    <h2>{t("monitor.firstOutput")}</h2>
    <dl>
      <div><dt>{t("monitor.framesPerSecond")}</dt><dd>{output.rate.toFixed(1)}</dd></div>
      <div><dt>{t("monitor.longestGap")}</dt><dd>{output.worstGapMs.toFixed(0)} ms</dd></div>
      <div><dt>{t("monitor.sent")}</dt><dd>{output.framesSent.toLocaleString(locale())}</dd></div>
      <div><dt>{t("monitor.faults")}</dt><dd>{output.faults}</dd></div>
      {#if output.droppedCommands > 0}<div><dt>{t("monitor.rejectedCommands")}</dt><dd>{output.droppedCommands}</dd></div>{/if}
    </dl>
    {#if output.mirror}
      <h2>{t("monitor.secondOutput")}</h2>
      <dl>
        <div><dt>{t("monitor.framesPerSecond")}</dt><dd>{output.mirror.rate.toFixed(1)}</dd></div>
        <div><dt>{t("monitor.longestGap")}</dt><dd>{output.mirror.worstGapMs.toFixed(0)} ms</dd></div>
        <div><dt>{t("monitor.sent")}</dt><dd>{output.mirror.framesSent.toLocaleString(locale())}</dd></div>
      </dl>
    {/if}
  </section>

  <section class="panel grid-panel">
    <div class="grid-tools">
      <h2>{t("monitor.channels")}</h2>
      {#if universes.length > 1}
        <div class="row" aria-label={t("monitor.universes")}>{#each universes as u}<button aria-pressed={universe === u} onclick={() => universe = u}>{t("monitor.universe", { n: u })}</button>{/each}</div>
      {/if}
      <div class="legend" aria-label={t("monitor.channelColours")}>
        <span><i class="patched"></i> {t("monitor.patched")}</span>
        <span><i class="testing"></i> {t("monitor.beingTested")}</span>
        <span><i class="selected"></i> {t("monitor.selected")}</span>
      </div>
      <label class="filter"><input type="checkbox" bind:checked={patchedOnly} /> {t("monitor.patchedOnly")}</label>
      <form class="jump" onsubmit={goToChannel}>
        <label for="channel-jump">{t("monitor.goToChannel")}</label>
        <input id="channel-jump" type="number" min="1" max="512" step="1" required bind:value={target} />
        <button type="submit">{t("monitor.go")}</button>
      </form>
    </div>
    <div class="scroll">
      <div class="cells">
        <ChannelLevels channels={visibleChannels} levels={frame} used={(i) => !!names[i]} />
        {#each visibleChannels as i (i)}
          <button class={{ chosen: channel === i + 1, test: tests.has(i + 1), used: names[i] }} aria-pressed={channel === i + 1} aria-label="{i + 1}, {names[i] ?? t("monitor.free")}: {frame[i] ?? 0}{tests.has(i + 1) ? `, ${t("monitor.beingTested")}` : ""}" title="{i + 1}: {names[i] ?? t("monitor.free")}" onclick={() => selectChannel(i + 1)}>{i + 1}</button>
        {/each}
      </div>
      {#if !visibleChannels.length}<p class="muted">{t("monitor.noChannels")}</p>{/if}
    </div>
  </section>

  <fieldset disabled={app.locked}><section class="panel row test-panel">
    <div class="who"><b>{t("monitor.channel", { number: `${universe > 1 ? `${universe}.` : ""}${channel}` })}</b><span class="muted">{names[channel - 1] ?? t("monitor.notUsed")}</span></div>
    <div class="test-controls">
      <input class="grow" type="range" min="0" max="255" aria-label={t("monitor.testLevel", { channel })} value={level} style:--fill={percent(level / 255)} oninput={(e) => test((held = numberOf(e) ?? 0))} onchange={() => setTimeout(() => (held = undefined), 300)} />
      <output>{level}</output>
      <button onclick={() => test(255)}>{t("monitor.holdAtFull")}</button>
      <button disabled={!tests.has(channel)} onclick={() => test(null)}>{t("monitor.returnToShow")}</button>
    </div>
    <p class="muted small full">{t("monitor.heldHelp")}</p>
  </section></fieldset>
</div>


<style>
  /* Only to switch its controls off together (editing locked): takes no space of its own. */
  fieldset { display: contents; }
  .layout { display: grid; grid-template-rows: auto auto minmax(0, 1fr) auto; gap: var(--sp-5); min-height: 0; }
  section { gap: 18px; }
  h2 { margin: 0; font-size: 14px; font-weight: 600; }
  .setup, .activity { align-items: center; flex-wrap: wrap; }
  .setup h2, .activity h2 { min-width: 92px; }
  .setup .ready { margin-left: auto; }
  dl { display: flex; gap: 22px; margin: 0; }
  dt { color: var(--muted); font-size: 12px; }
  dd { margin: 0; font-size: 15px; font-variant-numeric: tabular-nums; min-width: 56px; }
  .grid-panel { display: flex; flex-direction: column; min-height: 0; gap: 10px; }
  .grid-tools { display: flex; flex-wrap: wrap; gap: 10px 18px; align-items: center; }
  .legend { display: flex; flex-wrap: wrap; gap: 12px; color: var(--muted); font-size: 12px; }
  .legend span { display: inline-flex; align-items: center; gap: 5px; }
  .legend i { width: 10px; height: 10px; border: 2px solid transparent; border-radius: 2px; }
  .legend .patched { background: var(--text); }
  .legend .testing { border-color: var(--bad); }
  .legend .selected { border-color: #fff; }
  .filter { display: inline-flex; align-items: center; gap: 5px; white-space: nowrap; font-size: 12px; }
  .jump { display: flex; align-items: center; gap: 6px; margin-left: auto; font-size: 12px; }
  .jump input { width: 68px; }
  /* The levels are drawn by ChannelLevels, under the buttons: it knows these sizes. */
  .cells { position: relative; display: grid; grid-template-columns: repeat(auto-fill, minmax(42px, 1fr)); grid-auto-rows: 42px; gap: 4px; }
  .cells button { display: block; position: relative; padding: 0 0 21.5px; min-height: 0; line-height: 1.25; font-size: 11px; color: #a3aab3; font-variant-numeric: tabular-nums; background: none; border: 1px solid #ffffff08; border-radius: 4px; }
  .cells .used { border-top: 2px solid #aebdce; }
  .cells .test { border: 2px solid var(--bad); }
  .cells .chosen { outline: 2px solid #fff; outline-offset: -2px; }
  .cells .test.chosen { box-shadow: inset 0 0 0 4px #a63f39; }
  .cells button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .test-panel { flex-wrap: wrap; }
  .who { display: flex; align-items: baseline; gap: 12px; flex-basis: 100%; }
  .test-controls { display: flex; align-items: center; gap: 12px; width: 100%; }
  output { width: 30px; text-align: right; font-variant-numeric: tabular-nums; }
  .full { flex-basis: 100%; }
  .legend .patched { background: #aebdce; }
  .activity dd { font-size: 17px; }
  .test-panel { border-top-color: #647083; }
</style>
