<script lang="ts">
  // Live > Walk through…: the cue list, one look after the other, for whoever runs the next service or wants to check it at home.
  // Everything here is worked out from the show; the lights are not touched.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { darkCues } from "./darkCues";
  import { locale, t } from "./i18n.svelte";
  import { lookOf } from "./looks";
  import Modal from "./Modal.svelte";
  import StageView from "./StageView.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const show = $derived(app.show);
  let looks = $state.raw<api.Live["fixtures"][]>([]);
  /** The same without the effects, to tell who is in the dark. */
  let still = $state.raw<api.Live["fixtures"][]>([]);
  // Starts at the next cue when the list is running, else at the top.
  let at = $state(Math.max(0, Math.min(app.show.cues.findIndex((c) => c.id === app.live?.cue) + 1, app.show.cues.length - 1)));
  $effect(() => {
    void show;
    let mine = true;
    void app.attempt(async () => {
      const found = await Promise.all([api.walkCues(), api.walkCues(true)]);
      if (mine) [looks, still] = found;
    });
    return () => (mine = false);
  });
  // Someone may take cues out on another screen meanwhile.
  $effect(() => {
    if (!show.cues.length) onclose();
    else if (at >= show.cues.length) at = show.cues.length - 1;
  });

  const cue = $derived(show.cues[at]);
  const scene = $derived(show.scenes.find((s) => s.id === cue?.scene));
  const lights = $derived(looks[at] ?? {});
  const last = $derived(at >= show.cues.length - 1);
  /** A light this dim is off for anyone who looks. */
  const LIT = 0.02;
  const lit = $derived(Object.entries(lights).filter(([, light]) => light.brightness > LIT).map(([id]) => id));
  /** On, but not because of this cue: often meant, and the usual reason for "why is that one on?". */
  const left = $derived.by(() => {
    if (!scene || at === 0) return [];
    const mine = lookOf(show, scene);
    const rest = new Set(show.fixtures.filter((f) => lit.includes(f.id) && !mine[f.id]).map((f) => f.id));
    // Whole groups by their name, the biggest first, and then the single lights: "Hall" says more than nine lights.
    const names: string[] = [];
    for (const group of [...show.groups].sort((a, b) => b.fixtures.length - a.fixtures.length)) {
      if (group.fixtures.length < 2 || !group.fixtures.every((id) => rest.has(id))) continue;
      names.push(group.name);
      group.fixtures.forEach((id) => rest.delete(id));
    }
    return [...names, ...show.fixtures.filter((f) => rest.has(f.id)).map((f) => (f.description && f.description.length <= 25 ? f.description : f.name))];
  });
  const MOST = 6;
  /** For each cue the groups that should always be lit, as ticked below, and are not. */
  const dark = $derived(darkCues(show, still));
  const keep = (id: string, on: boolean) =>
    app.edit((s) => {
      const group = s.groups.find((g) => g.id === id);
      if (group) group.keepLit = on || undefined;
    });
  const meant = (on: boolean) =>
    app.edit((s) => {
      const c = s.cues.find((c) => c.id === cue.id);
      if (c) c.darkOnPurpose = on || undefined;
    });
  const effects = $derived((scene?.effects ?? []).map((id) => show.effects?.find((e) => e.id === id)?.name).filter((name) => name != null));
  const same = $derived.by(() => {
    const before = looks[at - 1];
    const effectsBefore = show.scenes.find((s) => s.id === show.cues[at - 1]?.scene)?.effects ?? [];
    if (!before || !looks[at] || effects.length || effectsBefore.length) return false;
    const seen = (l?: { color: string; brightness: number }) => (l && l.brightness > LIT ? `${l.color} ${l.brightness.toFixed(2)}` : "");
    return show.fixtures.every((f) => seen(before[f.id]) === seen(lights[f.id]));
  });
  const seconds = (n: number) => n.toLocaleString(locale(), { maximumFractionDigits: 1 });

  let row = $state<HTMLElement>();
  $effect(() => {
    void at;
    row?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });
  });
  function keydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).matches("input") || e.metaKey || e.ctrlKey || e.altKey) return;
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    at = Math.max(0, Math.min(at + step, show.cues.length - 1));
  }
  const note = (text: string) =>
    app.edit((s) => {
      const c = s.cues.find((c) => c.id === cue.id);
      if (c) c.note = text.trim();
    });
</script>

<svelte:window onkeydown={keydown} />

<Modal title={t("walk.title")} width={900} cancel={last ? false : t("remote.close")} submit={last ? t("remote.close") : t("walk.next")}
  {onclose} onsubmit={() => (last ? onclose() : (at += 1))}>
  {#snippet choices()}<button type="button" disabled={at === 0} onclick={() => (at -= 1)}>{t("walk.back")}</button>{/snippet}
  <div class="top"><p class="muted">{t("walk.hint")}</p>
    {#if !app.apart}<button type="button" title={t("practice.hint")} onclick={() => { onclose(); void app.practise(true); }}>{t("practice.start")}</button>{/if}</div>
  {#if !app.locked}
    <div class="keep" title={t("walk.keepHint")}>
      {#if show.groups.length}
        <b>{t("walk.keep")}</b>
        {#each show.groups as g (g.id)}<label class="row small"><input type="checkbox" checked={!!g.keepLit} onchange={(e) => keep(g.id, e.currentTarget.checked)} /> {g.name}</label>{/each}
      {:else}<span class="muted small">{t("walk.keepNone")}</span>{/if}
    </div>
  {/if}
  {#if cue}
    <div class="walk">
      <ol class="list" bind:this={row}>
        {#each show.cues as c, i (c.id)}
          <li><button type="button" class={["quiet", { here: i === at }]} aria-current={i === at ? "step" : undefined} onclick={() => (at = i)}><span>{i + 1}</span> {c.name || show.scenes.find((s) => s.id === c.scene)?.name}{#if dark[i]?.length && !c.darkOnPurpose}<b class="unlit" title={t("walk.unlit", { names: dark[i].join(", ") })}> ⚠<span class="hidden">{t("walk.unlit", { names: dark[i].join(", ") })}</span></b>{/if}</button></li>
        {/each}
      </ol>
      <div class="one">
        <div aria-live="polite">
          <small class="muted">{t("walk.place", { n: at + 1, total: show.cues.length })}</small>
          <h3>{cue.name || scene?.name}</h3>
          <p class="muted">{scene?.name} · {t("walk.fade", { seconds: seconds(cue.fade ?? scene?.fade ?? 0) })}</p>
        </div>
        <StageView height={300} only preview={{ name: cue.name || (scene?.name ?? ""), lights }} />
        {#if app.locked}
          {#if cue.note}<p class="when">{cue.note}</p>{/if}
        {:else}
          {#key cue.id}<input maxlength="160" aria-label={t("live.cueNote")} placeholder={t("live.cueNotePlaceholder")} value={cue.note ?? ""} onchange={(e) => note(e.currentTarget.value)} />{/key}
        {/if}
        {#if dark[at]?.length}
          <div class={["row", "dark", { meant: cue.darkOnPurpose }]}><b class="grow">{cue.darkOnPurpose ? "" : "⚠ "}{t("walk.unlit", { names: dark[at].join(", ") })}</b>
            {#if !app.locked}<label class="row small"><input type="checkbox" checked={!!cue.darkOnPurpose} onchange={(e) => meant(e.currentTarget.checked)} /> {t("walk.onPurpose")}</label>{/if}</div>
        {/if}
        <ul class="facts">
          {#if cue.follow != null && !last}<li>{t("cueSheet.follows", { seconds: seconds(cue.follow) })}</li>{/if}
          {#if looks[at] && !lit.length && !effects.length}<li>{t("walk.dark")}</li>{:else if same}<li>{t("walk.same")}</li>{/if}
          {#if effects.length}<li>{t("walk.moves", { names: effects.join(", ") })}</li>{/if}
          {#if left.length}<li>{t("walk.still", { names: left.slice(0, MOST).join(", ") + (left.length > MOST ? ` +${left.length - MOST}` : "") })}</li>{/if}
        </ul>
      </div>
    </div>
  {/if}
</Modal>

<style>
  .top { display: flex; align-items: center; justify-content: space-between; gap: 14px; }
  .top button { flex: none; }
  .walk { display: grid; grid-template-columns: 210px minmax(0, 1fr); gap: 18px; }
  .list { list-style: none; margin: 0; padding: 0 6px 0 0; max-height: 470px; overflow-y: auto; }
  .list button { width: 100%; text-align: start; padding: 6px 8px; overflow-wrap: anywhere; }
  .list span { display: inline-block; min-width: 1.6em; color: var(--muted); font-variant-numeric: tabular-nums; }
  .list .here { background: color-mix(in srgb, var(--accent) 22%, transparent); }
  .keep { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; margin: 10px 0; }
  .keep label, .dark label { gap: 6px; }
  .list .unlit { color: #ffb84d; }
  .list .hidden { position: absolute; width: 1px; min-width: 0; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .dark { padding: 6px 10px; border: 1px solid #ffb84d; border-radius: 8px; color: #ffb84d; }
  .dark label { color: var(--text); }
  .dark.meant { border-color: var(--line); color: var(--muted); }
  .one { display: grid; gap: 10px; align-content: start; min-width: 0; }
  h3, p { margin: 0; overflow-wrap: anywhere; }
  .when { font-weight: 600; }
  /* Always room for two lines, so Next stays under the pointer. */
  .facts { margin: 0; padding-inline-start: 18px; min-height: 48px; color: var(--muted); }
  @media (max-width: 760px) { .walk { grid-template-columns: 1fr; } .list { max-height: 120px; } }
</style>
