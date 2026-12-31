<script lang="ts">
  import PanelUpdatesDialog from "./PanelUpdatesDialog.svelte";
  import { panelUpdates } from "./panelUpdates.svelte";
  import LockButton from "./LockButton.svelte";
  import UpdateDialog from "./UpdateDialog.svelte";
  import CheckDialog from "./CheckDialog.svelte";
  import VersionsDialog from "./VersionsDialog.svelte";
  import * as api from "./api";
  import { features } from "./features.svelte";
  import { TABS, app, numberOf, percent, stream } from "./app.svelte";
  import { message, t, tn } from "./i18n.svelte";
  import { ready } from "./ready.svelte";

  const connection = $derived(app.status.output.connection);
  const output = $derived.by(() => {
    if (app.status.output.lost) return { tone: "bad", text: t("header.lightsLost") };
    if (connection.state === "searching") return { tone: "off", text: t("header.noInterface") };
    if (connection.state === "failed") return { tone: "bad", text: t("header.interfaceProblem") };
    const status = app.status.output;
    if (status.framesSent === 0) return { tone: "off", text: t("header.nothingSent") };
    if (status.rate <= 0) return { tone: "off", text: t("header.noFramesLately") };
    // After opening a show, the interface keeps getting the last look until something is pressed.
    if (!app.live?.live || app.status.example) return { tone: "good", text: t("header.holdingLook") };
    if (status.selection.mode === "artNet") return { tone: "good", text: t("header.sendingArtNet") };
    if (status.selection.mode === "sacn") return { tone: "good", text: t("header.sendingSacn") };
    return { tone: "good", text: t("header.dmxRunning") };
  });
  const mirror = $derived(app.status.output.mirror);
  const mirrorProblem = $derived(mirror && (mirror.connection.state !== "connected" || (mirror.framesSent > 0 && mirror.rate <= 0)));
  const master = $derived(app.live?.master ?? 1);
  const blackout = $derived(app.live?.blackout ?? false);
  /** Panic's look is on (house lights up) until a scene, cue, macro, blackout or the master changes it. */
  const panicking = $derived(app.live?.panic ?? false);
  const file = $derived(app.status.file);
  const tests = $derived(app.live?.universeTests
    ? app.live.universeTests.reduce((count, held) => count + Object.keys(held ?? {}).length, 0)
    : Object.keys(app.live?.tests ?? {}).length);

  function setMaster(e: Event) {
    const level = (numberOf(e) ?? 0) / 100;
    stream("master", () => api.perform({ do: "setMaster", level, fade: 0 }));
  }

  // Follow the band (23 Dec): LightUsher listens through the microphone and keeps the tempo on what the band plays.
  // Off with the window too: it never keeps listening unseen.
  let following = $state<api.Following | null>(null);
  let followTimer: ReturnType<typeof setInterval> | undefined;
  // A medley: the band moved on to another tempo. The song macro with that tempo (double and half count the same),
  // if there is one; pressing it is still the operator's choice.
  const sameTempo = (a: number, b: number, by: number) => {
    const octaves = Math.log2(a / b);
    return Math.abs(octaves - Math.round(octaves)) < Math.log2(1 + by);
  };
  const nextSong = $derived.by(() => {
    const heard = following?.elsewhere;
    if (!heard) return null;
    // The macro list is the set list: the song after the one playing wins when its tempo fits; otherwise the song
    // whose tempo is nearest. The song playing now is never offered.
    const macros = app.show.macros;
    const playing = macros.findLastIndex((m) => m.song && app.live?.macros.includes(m.id));
    let best: { macro: api.Macro; off: number } | null = null;
    for (const [i, macro] of macros.entries()) {
      const first = macro.steps[0]?.action;
      if (!macro.song || i === playing || first?.do !== "setTempo" || !sameTempo(first.bpm, heard, 0.06)) continue;
      const octaves = Math.log2(first.bpm / heard);
      const off = Math.abs(octaves - Math.round(octaves)) - (playing >= 0 && i === playing + 1 ? 1 : 0);
      if (!best || off < best.off) best = { macro, off };
    }
    return best?.macro ?? null;
  });
  const bandAt = $derived(Math.round(following?.elsewhere ?? 0));

  async function toggleFollow() {
    if (following) {
      clearInterval(followTimer);
      following = null;
      await app.attempt(api.followStop);
      return;
    }
    const input = localStorage.getItem(api.INPUT_KEY) || null;
    const started = await app.attempt(() => api.followStart(input).then(() => true));
    if (!started) return;
    following = { heard: null, locked: false, level: 0, problem: null, elsewhere: null };
    followTimer = setInterval(async () => {
      const now = await api.followState();
      if (!now) {
        clearInterval(followTimer);
        following = null;
      } else following = now;
    }, 500);
  }
</script>

<header class={{ service: app.service }}>
  <div class="lead">
  {#if app.service}<b class="view">{t("service.title")}</b>{:else}<nav>
    {#each TABS.filter((tab) => tab !== "Building" || features.on("building")) as tab (tab)}
      <button class={{ current: app.tab === tab }} aria-current={app.tab === tab ? "page" : undefined} onclick={() => (app.tab = tab)}>{t(`tabs.${tab.toLowerCase()}`)}</button>
    {/each}
  </nav>{/if}
  <button class="status {output.tone}" title={output.text} onclick={() => (app.service ? (ready.open = true) : (app.tab = "Monitor"))}><i></i><span class="text">{output.text}</span>{#if mirrorProblem}<small class="bad">{t("header.mirrorProblem")}</small>{/if}</button>
  {#if tests}<button class="on" onclick={() => app.attempt(api.clearTests)}>{tn("header.testsHeld", tests)}</button>{/if}
  {#if !app.service && app.tab !== "Live" && app.status.messages?.length}
    {const seen = $derived(app.status.messages.filter((m) => m.state === "seen").length)}
    <button class={{ on: seen < app.status.messages.length }} title={app.status.messages.map((m) => m.text).filter((text, i, all) => all.indexOf(text) === i).join(" · ")} onclick={() => (app.tab = "Live")}>✉︎ {t("messages.seenBy", { seen, all: app.status.messages.length })}</button>
  {/if}
  <span class="grow"></span>
  {#if panelUpdates.news && !app.service}
    <button class={["update", { bad: !panelUpdates.active }]} title={t("remote.reviewTitle")} onclick={() => panelUpdates.review()}>
      {panelUpdates.active ? t("header.panelUpdates", { done: panelUpdates.done, all: panelUpdates.selected.length }) : t("header.panelsNotUpdated", { count: panelUpdates.failed })}</button>
  {/if}
  {#if app.update && !app.service}<button class="update" title={t("header.whatsNew", { version: app.update.version })} onclick={() => (app.showUpdate = true)}>{t("header.update", { version: app.update.version })}</button>{/if}
  {#if file && !app.service}
    <span class="show" title={file.path ?? t("header.notSaved")}>
      <span class="name">{file.name}</span>
      {#if file.edited}<button class="quiet save" title={t("header.saveChanges", { name: file.name })} onclick={() => app.menu("save")}>{t("header.save")}</button>{/if}
    </span>
  {/if}
  {#if !app.service}
    <button class="to-service" aria-label={t("service.title")} title={t("service.hint")} onclick={() => app.menu("service")}>
      <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path d="M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" fill="currentColor" /></svg>
    </button>
    <LockButton />
  {/if}
  <button class="to-service" aria-label={t("help.here")} title={t("help.here")} onclick={() => app.attempt(() => api.openHelp(app.service ? "service-view" : app.tab.toLowerCase()))}><b>?</b></button>
  <!-- Following the band never goes on unseen. -->
  {#if following || (!app.service && (features.on("songs") || features.on("macros")) && ((app.show.effects ?? []).some((e) => e.beats) || app.show.macros.some((m) => m.steps.some((s) => s.beats != null))))}
    <button class="tap" title={t("header.tapHint")} onclick={() => app.perform({ do: "tapTempo" })}>{t("header.tap")} <small>{Math.round(app.live?.tempo ?? 120)}</small></button>
    <button class={["follow", { on: following, locked: following?.locked }]} aria-pressed={!!following} title={following ? (following.locked ? t("header.followingLocked") : t("header.followingHolding")) : t("header.followHint")} onclick={toggleFollow}>
      <i></i>{t("header.follow")}
    </button>
    {#if nextSong}
      <button class="next-song" title={t("header.nextSongHint", { bpm: bandAt, name: nextSong.name })} onclick={() => nextSong && app.perform({ do: "runMacro", macro: nextSong.id })}><span>{t("header.nextSong", { name: nextSong.name })}</span></button>
    {:else if bandAt}
      <button class="next-song" title={t("header.bandAtHint", { bpm: bandAt })} onclick={() => app.perform({ do: "setTempo", bpm: bandAt })}><span>{t("header.bandAt", { bpm: bandAt })}</span></button>
    {/if}
  {/if}
  </div>
  <label class="master" title={t("header.master")}>
    <span class="word">{t("header.master")}</span>
    <input type="range" aria-label={t("header.master")} min="0" max="100" value={master * 100} style:--fill={percent(master)} oninput={setMaster} />
    <output>{percent(master)}</output>
  </label>
  <button class={["blackout", { active: blackout }]} aria-pressed={blackout} onclick={() => app.perform({ do: "blackout", on: !blackout })}>
    {blackout ? t("header.blackoutOn") : t("header.blackout")}
  </button>
  <button class={["panic", { active: panicking }]} aria-pressed={panicking} title={panicking ? t("header.panicOnHint") : t("header.panicHint")} onclick={() => app.perform({ do: "panic" })}>{panicking ? t("header.panicOn") : t("header.panic")}</button>
</header>
{#if panelUpdates.open}<PanelUpdatesDialog />{/if}
{#if app.showUpdate}<UpdateDialog />{/if}
{#if app.showCheck || (app.live?.check && !app.live.check.taken)}<CheckDialog />{/if}
{#if app.showVersions}<VersionsDialog onclose={() => (app.showVersions = false)} />{/if}
{#if app.problem || app.status.saveError || app.status.output.lost || connection.state === "failed"}
  <div class="trouble" role="alert">
    {#if app.status.saveError}<div>{message(app.status.saveError)}</div>{/if}
    {#if app.status.output.lost}<div>{t("header.lightsLostHelp")}</div>
    {:else if connection.state === "failed"}<div>{t("header.outputFailed", { reason: message(connection.reason) })}</div>{/if}
    {#if app.problem}<div class="action-problem"><span class="grow">{app.problem}</span><button class="quiet" onclick={() => (app.problem = "")}>{t("header.dismiss")}</button></div>{/if}
  </div>
{/if}

<style>
  .tap { white-space: nowrap; }
  .next-song { position: relative; min-width: 52px; max-width: 220px; border-color: var(--accent); color: var(--accent); }
  .next-song span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .next-song::after { content: ""; position: absolute; inset: -1px; border-radius: inherit; box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 35%, transparent); opacity: 0;
    pointer-events: none; animation: breathe 1.6s ease-in-out infinite alternate; }
  .follow { white-space: nowrap; display: flex; align-items: center; gap: 6px; }
  .follow i { width: 8px; height: 8px; border-radius: 50%; background: #747b84; }
  .follow.on { border-color: var(--accent); }
  .follow.on i { background: var(--accent); }
  .follow.locked i { background: var(--good); }
  .tap small { color: var(--muted); font-variant-numeric: tabular-nums; }
  header { display: flex; align-items: center; gap: 10px; padding: 10px 14px; background: var(--panel); border-bottom: 1px solid var(--line); }
  /* Everything but the master, Blackout and Panic, which never leave the window: what does not fit here can be scrolled to.
     The room around it is for the outlines of its buttons. */
  .lead { flex: 1; display: flex; align-items: center; gap: inherit; min-width: 0; margin: -5px; padding: 5px; overflow-x: auto; scrollbar-width: none; }
  .lead::-webkit-scrollbar { display: none; }
  .lead > :global(*) { flex-shrink: 0; }
  .lead > :global(.status), .lead > .show, .lead > .next-song { flex-shrink: 1; }
  nav { display: flex; gap: 2px; }
  nav button { background: none; border-color: transparent; color: var(--muted); padding: 3px 12px; white-space: nowrap; }
  nav .current { color: var(--text); background: var(--raised); }
  .status { background: none; border-color: transparent; color: var(--muted); display: flex; align-items: center; gap: 7px; white-space: nowrap; min-width: 0; }
  .status .text { overflow: hidden; text-overflow: ellipsis; }
  i { flex: none; width: 9px; height: 9px; border-radius: 50%; background: #747b84; }
  .good i { background: var(--good); }
  .bad i { background: var(--bad); }
  .bad { color: var(--bad); }
  .show { display: flex; align-items: center; gap: 8px; min-width: 0; color: var(--muted); padding-right: 14px; margin-right: 4px; border-right: 1px solid var(--line); }
  .show .name { max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .save { min-height: 28px; padding: 2px 12px; color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, transparent); }
  .master { display: flex; align-items: center; gap: 9px; color: var(--muted); }
  .master input { width: 130px; }
  output { width: 38px; font-size: var(--fs-label); font-weight: 600; font-variant-numeric: tabular-nums; color: var(--text); }
  .blackout, .panic { min-height: 36px; font-weight: 600; }
  .blackout { min-width: 124px; }
  /* Whatever else is up here gives way first. */
  .blackout, .panic { flex: none; }
  .blackout.active { background: #c4343a; border-color: #c4343a; color: #fff; }
  .panic { background: #f1f3f5; border-color: #f1f3f5; color: #15171a; }
  .panic:hover:not(:disabled) { background: #fff; }
  .panic.active { background: #c4343a; border-color: #c4343a; color: #fff; }
  .panic.active:hover:not(:disabled) { background: #c4343a; }
  .trouble { display: grid; gap: 4px; padding: 7px 16px; background: #43201f; color: #ffd5d1; -webkit-user-select: text; user-select: text; }
  .action-problem { display: flex; align-items: center; gap: 10px; }
  .to-service { flex: none; display: grid; place-items: center; min-height: 30px; padding: 4px 8px; background: none; border-color: transparent; color: var(--muted); }
  /* The service view has the room for what is left here to be big. */
  .view { font-size: 16px; white-space: nowrap; }
  .service .blackout, .service .panic { min-height: 48px; padding-inline: 20px; font-size: 16px; }
  .service .master input { width: 200px; }
  @media (max-width: 1400px) {
    nav button { padding-inline: 8px; }
    .master input { width: 90px; }
  }
  /* A narrow window (down to 900 px) keeps Blackout and Panic in view: tighter tabs, a shorter master, and the output
     status as its dot alone (its words in the tooltip, and on Monitor). */
  @media (max-width: 1180px) {
    header { gap: 6px; padding: 10px 10px; }
    nav button { padding: 3px 4px; }
    header:not(.service) .follow { font-size: 0; gap: 0; }
    .follow i { width: 11px; height: 11px; }
    .master .word { display: none; }
    .status .text { display: none; }
    .show { padding-right: 0; margin-right: 0; border-right: 0; }
    .show .name { max-width: 70px; }
    .master input { width: 76px; }
    .service .master input { width: 130px; }
    .service .status .text { display: inline; }
    .blackout { min-width: 104px; }
  }
  .update { flex: none; white-space: nowrap; min-height: 30px; padding: 2px 12px; color: var(--accent); border-color: color-mix(in srgb, var(--accent) 55%, transparent); background: none; }
  @media (max-width: 1180px) { .update { padding: 2px 6px; } }
  /* While on, they breathe: a darker red over the button, behind its words, comes and goes. Fading a layer is the one
     kind of animation the Mac's graphics do by themselves; a changing background colour kept a processor core 13% busy. */
  .blackout.active, .panic.active { position: relative; isolation: isolate; }
  .blackout.active::before, .panic.active::before { content: ""; position: absolute; inset: -1px; z-index: -1; border-radius: inherit; background: #a52a2e; opacity: 0;
    animation: breathe 1.2s infinite alternate; }
  @keyframes breathe { to { opacity: 1; } }
</style>
