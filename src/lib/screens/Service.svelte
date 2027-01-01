<script lang="ts">
  // The service view: what a volunteer needs during a service, big, and nothing else. Live without its lists, picture and
  // tools; editing is locked while it is open (`app.locked`). Blackout, Panic and the master are in the top bar as always.
  import { app, inkOn, typing } from "../app.svelte";
  import { t, tn, pieces } from "../i18n.svelte";
  import { brokenIn, colorsOf } from "../looks";
  import { ready } from "../ready.svelte";
  import ClockBar from "../ClockBar.svelte";
  import HandBar from "../HandBar.svelte";
  import HandoverNote from "../HandoverNote.svelte";
  import LiveFaders from "../LiveFaders.svelte";
  import ProPresenterBar from "../ProPresenterBar.svelte";

  const show = $derived(app.show);
  const live = $derived(app.live);
  const hidden = $derived(new Set(show.serviceHidden ?? []));
  const scenes = $derived(show.scenes.filter((s) => !hidden.has(s.id)));
  /** One without a button has it while it runs, so that it can be stopped: at the end, where it moves none of the others. */
  const macros = $derived([...show.macros.filter((m) => !hidden.has(m.id)), ...show.macros.filter((m) => hidden.has(m.id) && live?.macros.includes(m.id))]);
  /** Few buttons are bigger. */
  const few = $derived(show.scenes.length + show.macros.length - hidden.size <= 9);
  const strips = $derived(new Map(scenes.map((s) => [s.id, colorsOf(show, s)])));
  const sceneName = (id: string) => show.scenes.find((s) => s.id === id)?.name ?? "";

  const current = $derived(show.cues.findIndex((c) => c.id === live?.cue));
  const next = $derived(show.cues[current + 1]);
  const previous = $derived(show.cues[current - 1]);
  const dark = $derived.by(() => {
    const coming = show.scenes.find((s) => s.id === next?.scene);
    return coming ? brokenIn(show, coming) : [];
  });
  const safe = $derived(show.scenes.find((s) => s.id === show.safeLook));
  const before = $derived((live?.before ?? []).map(sceneName).filter(Boolean).join(", "));
  /** Also what has no button here: a cue, ProPresenter or a set time may have started it. */
  const on = $derived.by(() => {
    if (!live) return "";
    if (live.blackout) return t("header.blackoutOn");
    if (live.panic) return t("header.panicOn");
    // The lights keep the look they had until the first press.
    if (!app.apart && !live.live && show.fixtures.length) return t("live.notYet");
    const names = [...live.scenes.map(sceneName), ...show.macros.filter((m) => live.macros.includes(m.id)).map((m) => m.name)].filter(Boolean);
    return names.join(", ") || t("live.none");
  });

  /** On without a button here: it can still be turned off, under On now. */
  const others = $derived(live && !live.blackout && !live.panic ? show.scenes.filter((s) => hidden.has(s.id) && live.scenes.includes(s.id)) : []);

  function keydown(e: KeyboardEvent) {
    if (e.code !== "Space" || e.repeat || e.defaultPrevented || typing() || document.querySelector("dialog[open]")) return;
    // Space on a button reached with the keyboard presses that button, not GO.
    if (document.activeElement?.matches("button:focus-visible, input[type=checkbox]:focus-visible, select")) return;
    e.preventDefault();
    if (next) app.perform({ do: "go" });
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="view">
  <div class="left">
    <div class="scroll buttons">
      <HandoverNote />
      {#if !scenes.length && !macros.length}
        <p class="empty">{t(show.scenes.length ? "service.allHidden" : "service.noScenes")}</p>
      {/if}
      <div class={["grid", { few }]}>
        {#each scenes as s (s.id)}
          {const active = $derived(!!live?.scenes.includes(s.id))}
          <div class={["pad", { active }]} style:--color={s.color} style:--ink={inkOn(s.color)}>
            <button class="fire" aria-pressed={active} onclick={() => app.perform({ do: "fireScene", scene: s.id, fade: null })}>
              <b>{s.name}</b>
              <span class="strip" aria-hidden="true">{#each strips.get(s.id) ?? [] as c (c.color)}<i style:background={c.color} style:flex-grow={c.share}></i>{/each}</span>
            </button>
            {#if active}<button class="off" aria-label={t("live.turnOff", { name: s.name })} onclick={() => app.perform({ do: "releaseScene", scene: s.id, fade: null })}>{t("live.off")}</button>{/if}
          </div>
        {/each}
      </div>
      {#if macros.length}
        <h2>{t("live.macros")}</h2>
        <div class={["grid", { few }]}>
          {#each macros as m (m.id)}
            {const active = $derived(!!live?.macros.includes(m.id))}
            <div class={["pad", { active }]} style:--color={m.color} style:--ink={inkOn(m.color)}>
              <button class="fire" aria-pressed={active} onclick={() => app.perform({ do: "runMacro", macro: m.id })}>
                <b>{m.name}</b>
                <small>{active ? t(m.repeat || m.song ? "live.runningPressToStop" : "live.running") : tn("live.steps", m.steps.length)}</small>
              </button>
              {#if active && !m.repeat && !m.song}<button class="off" aria-label={t("live.stopMacro", { name: m.name })} onclick={() => app.perform({ do: "stopMacro", macro: m.id })}>{t("live.stop")}</button>{/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
    <!-- Under the buttons, so that none of them moves when a line comes or goes. -->
    <div class="under">
      <div class="big"><LiveFaders /></div>
      {#if !app.apart}<HandBar />{/if}
      <ProPresenterBar />
      {#if !app.apart}<ClockBar />{/if}
    </div>
  </div>

  <section class="panel side">
    <div class="scroll words">
      <p class="now" role="status"><small>{t("service.on")}</small><b>{on}</b></p>
      {#if others.length}
        <div class="row">{#each others as s (s.id)}<button onclick={() => app.perform({ do: "releaseScene", scene: s.id, fade: null })}>{t("live.turnOff", { name: s.name })}</button>{/each}</div>
      {/if}
      {#if show.cues.length}
        <p class="next"><small>{t("live.nextLabel")}</small><b>{next ? next.name || sceneName(next.scene) : t("live.endOfList")}</b></p>
        {#if next?.note}<p class="when">{next.note}</p>{/if}
        {#if dark.length}<p class="muted" role="status">⚠ {t("live.cueBroken", { names: dark.join(", ") })}</p>{/if}
      {/if}
      {#if live?.followIn != null}
        <div class="follow"><span>{next ? t("live.followsIn", { name: next.name, n: Math.ceil(live.followIn) }) : t("live.movesOnIn", { n: Math.ceil(live.followIn) })}</span><button onclick={() => app.perform({ do: "stopCues" })}>{t("live.stopAuto")}</button></div>
      {/if}
    </div>
    {#if show.cues.length}
      <button class="primary go" disabled={!next} onclick={() => app.perform({ do: "go" })}>
        {#if next}<span>{#each pieces("live.goCue") as p}{#if p.slot === "name"}<b>{next.name || sceneName(next.scene)}</b>{:else}{p.text}{/if}{/each}</span><small>{t("live.spaceInFront")}</small>{:else}{t("live.endOfList")}{/if}
      </button>
    {/if}
    <div class="pair">
      {#if show.cues.length}
        <button disabled={current <= 0 && live?.followIn == null} onclick={() => app.perform({ do: "back" })}><span>{t("live.back")}</span><small>{previous?.name ?? ""}</small></button>
      {/if}
      <button title={t("live.beforeHint")} disabled={!live?.before || live.panic} onclick={() => app.perform({ do: "lookBefore" })}><span>↶ {t("live.before")}</span><small>{before}</small></button>
    </div>
    {#if safe}
      <button class={["safe", { on: live?.safe }]} aria-pressed={!!live?.safe} title={t("live.safeHint")} onclick={() => app.perform({ do: "safeLook" })}>
        <span>{t("live.safe")}</span><small>{live?.safe && live.byHand ? t("live.safeOn") : safe.name}</small></button>
    {/if}
    <div class="row foot">
      <button class="quiet" onclick={() => (ready.open = true)}>{t("monitor.readyButton")}</button>
      <button class="quiet" onclick={() => (app.askingService = true)}>{t("service.leave")}</button>
    </div>
  </section>
</div>

<style>
  .view { display: grid; grid-template-columns: minmax(0, 1fr) 380px; gap: var(--sp-5); min-height: 0; }
  .left { display: grid; grid-template-rows: minmax(0, 1fr) auto; min-height: 0; min-width: 0; gap: 12px; }
  .buttons { min-height: 0; }
  .buttons h2 { margin: 18px 0 10px; }
  .empty { font-size: 16px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px; }
  .grid.few { grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); }
  .pad { position: relative; display: grid; }
  .fire { display: grid; align-content: center; gap: 8px; min-width: 0; min-height: 116px; padding: 12px 18px; text-align: left; border-left: 8px solid var(--color); border-radius: 12px; box-shadow: inset 0 1px 0 var(--edge); }
  .few .fire { min-height: 150px; }
  .fire b { font-size: 21px; line-height: 1.25; font-weight: 650; overflow-wrap: anywhere; }
  .few .fire b { font-size: 25px; }
  .active .fire { background: var(--color); border-color: var(--color); color: var(--ink); }
  .active .fire small { color: inherit; }
  .strip { display: flex; gap: 1px; height: 10px; border-radius: 3px; overflow: hidden; background: #0007; box-shadow: 0 0 0 1px #ffffff14; }
  .strip i { flex-basis: 0; min-width: 4px; }
  /* In the corner above the name, where it hides nothing: a button keeps its size as it lights up. */
  .off { position: absolute; right: 8px; top: 8px; min-height: 32px; background: #0006; color: #fff; border-color: transparent; }
  .off:hover:not(:disabled) { background: #000a; }
  .under { min-width: 0; }
  .under > :global(:last-child) { margin-bottom: 0; }
  .big { zoom: 1.2; }
  small { color: var(--muted); }
  .side { display: grid; grid-template-rows: minmax(0, 1fr); grid-auto-rows: auto; gap: 12px; }
  .words { display: grid; align-content: start; gap: 16px; min-height: 0; overflow-wrap: anywhere; }
  .words p b { display: block; font-size: 24px; line-height: 1.25; font-weight: 650; }
  .words small { font-size: 13px; }
  .words .next b { font-size: 20px; }
  .words .row button { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { color: var(--accent); font-size: 17px; font-weight: 600; }
  .follow { display: flex; align-items: center; justify-content: space-between; gap: 10px; color: var(--accent); font-size: 14px; }
  .follow button { flex: none; }
  .go, .pair button { display: grid; align-content: center; justify-items: center; gap: 2px; min-width: 0; line-height: 1.2; }
  .go { min-height: 130px; border-radius: 12px; font-size: 27px; }
  .go small { color: inherit; opacity: 0.7; font-size: 13px; font-weight: 400; }
  .go span, .pair small { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pair { display: grid; grid-auto-columns: minmax(0, 1fr); grid-auto-flow: column; gap: 10px; }
  .pair button { min-height: 66px; font-size: 16px; }
  .pair small { min-height: 1.2em; font-size: 12px; }
  .safe { display: flex; align-items: center; justify-content: center; gap: 10px; min-width: 0; min-height: 66px; border: 1px solid #4f9d74; background: color-mix(in srgb, #4f9d74 16%, transparent); font-size: 18px; }
  .safe span { flex: none; font-weight: 650; }
  .safe small { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .safe.on, .safe.on:hover { background: #7fd6a4; border-color: #7fd6a4; color: #0d2117; }
  .safe.on small { color: inherit; }
  .foot { justify-content: space-between; border-top: 1px solid var(--line); padding-top: 8px; }
  .foot button { min-width: 0; }
  @media (max-width: 1100px) {
    .view { grid-template-columns: minmax(0, 1fr) 320px; }
    .grid.few { grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); }
    .foot { flex-wrap: nowrap; }
    .foot button { padding-inline: 4px; font-size: 12px; }
  }
  /* A low window: more buttons in view, and the next cue's name and note not cut off. */
  @media (max-height: 760px) {
    .fire, .few .fire { min-height: 88px; padding-block: 8px; }
    .few .fire b { font-size: 21px; }
    .side { gap: 8px; padding-block: 10px; }
    .words { gap: 8px; }
    .words p b, .words .next b { font-size: 18px; }
    .when { font-size: 15px; }
    .go { min-height: 88px; font-size: 23px; }
    .pair button { min-height: 52px; font-size: 14px; }
    .safe { min-height: 50px; font-size: 16px; }
    .big { zoom: 1; }
  }
</style>
