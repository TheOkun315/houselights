<script lang="ts">
  // Remote › ProPresenter: scenes follow what ProPresenter shows, read over its own network, with no MIDI notes on the
  // slides. One rule for each name: "header Worship starts WORSHIP".
  import * as api from "./api";
  import { PRO_PRESENTER_KINDS } from "./api";
  import type { Action, ProPresenterKind, ProPresenterNames, ProPresenterRule } from "./api";
  import ActionEditor from "./ActionEditor.svelte";
  import DraftInput from "./DraftInput.svelte";
  import { app } from "./app.svelte";
  import { message, t, tn } from "./i18n.svelte";
  import PlanDialog from "./PlanDialog.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();

  const settings = $derived(app.show.proPresenter);
  const link = $derived(app.status.proPresenter);
  const showing = $derived(link.showing);
  const set = (part: object) => app.edit((s) => Object.assign(s.proPresenter, part));

  const KIND: Record<ProPresenterKind, string> = {
    label: "proPresenter.kindLabel", group: "proPresenter.kindGroup", item: "proPresenter.kindItem",
    header: "proPresenter.kindHeader", library: "proPresenter.kindLibrary",
  };
  const status = $derived(
    link.link === "connected" ? t("proPresenter.connected", { version: link.version })
      : link.link === "failed" ? t("proPresenter.notConnected")
      : link.link === "looking" ? t("proPresenter.looking")
      : t("proPresenter.off"),
  );

  let checking = $state(false);

  /** Another computer was chosen, but its address is not typed yet. */
  let elsewhere = $state(false);
  const other = $derived(settings.host.trim() !== "" || elsewhere);
  function runsOn(where: string) {
    elsewhere = where === "other";
    if (!elsewhere) set({ host: "", port: 0 });
  }
  const setPort = (text: string) => {
    const port = Math.round(Number(text));
    set({ port: Number.isFinite(port) && port > 0 && port < 65536 ? port : 0 });
  };

  /** What is showing, with the names a rule can use, the broadest first: that is the order they are read in. */
  const shown = $derived(
    ([["library", showing.library], ["header", showing.header], ["item", showing.item || showing.presentation], ["group", showing.group], ["label", showing.label]] as [ProPresenterKind, string][])
      .filter(([, name]) => name.trim())
      .map(([kind, name]) => ({ kind, name, ruled: ruled(kind, name) })),
  );
  const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  function ruled(kind: ProPresenterKind, name: string) {
    return settings.rules.some((r) => r.kind === kind && r.how === "is" && same(r.text, name));
  }

  // Names to choose from, read when the section is open and the playlist changes, and again when a name is about to be
  // typed: the playlist may have been edited meanwhile.
  let names = $state<ProPresenterNames | null>(null);
  let read = 0;
  async function readNames() {
    if (link.link !== "connected" || Date.now() - read < 5000) return;
    read = Date.now();
    names = await api.proPresenterNames().catch(() => names);
  }
  $effect(() => {
    void [showing.playlist, showing.presentation];
    if (open && link.link === "connected") { read = 0; readNames(); }
    if (link.link !== "connected") names = null;
  });
  const choices = $derived<Record<ProPresenterKind, string[]>>({
    label: names?.labels ?? [], group: names?.groups ?? [], item: names?.items ?? [], header: names?.headers ?? [], library: names?.libraries ?? [],
  });
  /** The playlist's headers that start nothing yet: the quickest way to set up a service. */
  const bare = $derived((names?.headers ?? []).filter((h) => !ruled("header", h)));

  /** The slides may still have the MIDI notes from before. */
  const notesToo = $derived(settings.enabled && settings.rules.length > 0 && app.show.midi.enabled && app.show.midi.mappings.some((m) => m.kind !== "control"));

  /** The scene that is on now is the likeliest one for a rule made from what is showing now. */
  function likely(): Action {
    const on = app.live?.scenes.filter((id) => app.show.scenes.some((s) => s.id === id)) ?? [];
    const scene = on.at(-1) ?? app.show.scenes[0]?.id;
    return scene ? { do: "fireScene", scene, fade: null } : { do: "go" };
  }
  const add = (kind: ProPresenterKind, text: string, action: Action = likely()) =>
    app.edit((s) => s.proPresenter.rules.push({ kind, how: "is", text, action }));
  const change = (i: number, part: Partial<ProPresenterRule>) => app.edit((s) => Object.assign(s.proPresenter.rules[i], part));
</script>

<details class="group" data-section="propresenter" bind:open>
  <summary class="row">
    <h2>{t("proPresenter.title")}</h2>
    <span class={["state", link.link]}>{status}</span>
    <span class="muted small">{tn("proPresenter.rules", settings.rules.length)}</span>
  </summary>
  <p class="muted small">{t("proPresenter.intro")}</p>
  <div class="row">
    <label class="row"><input type="checkbox" checked={settings.enabled} onchange={(e) => set({ enabled: e.currentTarget.checked })} /> {t("proPresenter.follow")}</label>
    <label class="row">{t("proPresenter.runsOn")}
      <select value={other ? "other" : "here"} onchange={(e) => runsOn(e.currentTarget.value)}>
        <option value="here">{t("proPresenter.thisMac")}</option>
        <option value="other">{t("proPresenter.otherComputer")}</option>
      </select></label>
    {#if other}
      <label class="row">{t("proPresenter.address")}
        <DraftInput owner="proPresenter.host" value={settings.host} placeholder="192.168.1.20" spellcheck="false" save={(_, text) => set({ host: text.trim() })} /></label>
    {/if}
    <label class="row">{t("proPresenter.port")}
      <DraftInput owner="proPresenter.port" class="port" inputmode="numeric" value={settings.port || ""} placeholder={other ? "50001" : t("proPresenter.portFound")} save={(_, text) => setPort(text)} /></label>
  </div>
  {#if link.problem}<p class="failed" role="status">{message(link.problem)}</p>
  {:else if !settings.enabled || link.link !== "connected"}<p class="muted small">{t("proPresenter.setup")}</p>{/if}

  {#if link.link === "connected"}
    <div class="showing" aria-live="polite">
      <span class="muted">{t("proPresenter.showingNow")}</span>
      {#each shown as n (n.kind)}
        <button class="name" disabled={n.ruled} title={n.ruled ? undefined : t("proPresenter.makeRule")} onclick={() => add(n.kind, n.name)}>
          <small>{t(KIND[n.kind])}</small><b>{n.name}</b><span aria-hidden="true">{n.ruled ? "✓" : "+"}</span></button>
      {:else}<span class="muted">{t("proPresenter.nothingShowing")}</span>{/each}
    </div>
    {#if bare.length && app.show.scenes.length}
      <div class="headers">
        <p class="muted small">{t("proPresenter.headersIn", { playlist: names?.playlist ?? "" })}</p>
        {#each bare as header (header)}
          <label class="row"><b>{header}</b>
            <select value="" onchange={(e) => { const scene = e.currentTarget.value; e.currentTarget.value = ""; add("header", header, { do: "fireScene", scene, fade: null }); }}>
              <option value="" disabled>{t("proPresenter.chooseScene")}</option>
              {#each app.show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
            </select></label>
        {/each}
      </div>
    {/if}
  {/if}

  {#if link.link === "connected" && settings.rules.length}
    <div class="row"><button onclick={() => (checking = true)}>{t("plan.open")}</button><span class="muted small">{t("plan.hint")}</span></div>
  {/if}
  {#each settings.rules as r, i (i)}
    <div class={["rule", { now: link.rule === i }]}>
      <div class="what">
        <select aria-label={t("proPresenter.whichName")} value={r.kind} onchange={(e) => change(i, { kind: e.currentTarget.value as ProPresenterKind })}>
          {#each [...PRO_PRESENTER_KINDS].reverse() as kind (kind)}<option value={kind}>{t(KIND[kind])}</option>{/each}
        </select>
        <select aria-label={t("proPresenter.howToCompare")} value={r.how} onchange={(e) => change(i, { how: e.currentTarget.value as ProPresenterRule["how"] })}>
          <option value="is">{t("proPresenter.howIs")}</option>
          <option value="starts">{t("proPresenter.howStarts")}</option>
          <option value="contains">{t("proPresenter.howContains")}</option>
        </select>
        <DraftInput owner={`proPresenter.rule${i}`} aria-label={t("proPresenter.nameThere")} placeholder={t("proPresenter.nameThere")} value={r.text}
          list={`proPresenter-${r.kind}`} spellcheck="false" onfocus={readNames} save={(_, text) => change(i, { text })} />
        <span class="arrow" aria-hidden="true">→</span>
        <ActionEditor numbers={false} action={r.action} onchange={(action) => change(i, { action })} />
      </div>
      <span class="now-tag" title={t("proPresenter.nowHint")}>{t("proPresenter.now")}</span>
      <button class="quiet delete" onclick={() => app.edit((s) => s.proPresenter.rules.splice(i, 1))}>{t("remote.delete")}</button>
    </div>
  {/each}
  {#each PRO_PRESENTER_KINDS as kind (kind)}
    <datalist id={`proPresenter-${kind}`}>{#each choices[kind] as name (name)}<option value={name}></option>{/each}</datalist>
  {/each}
  <div class="row"><button onclick={() => add("header", bare[0] ?? "")}>{t("proPresenter.addRule")}</button></div>
  <p class="muted small">{t("proPresenter.whichWins")} {t("proPresenter.adds")}</p>
  {#if notesToo}<p class="small">{t("proPresenter.notesToo")}</p>{/if}
</details>

{#if checking}<PlanDialog onclose={() => (checking = false)} />{/if}

<style>
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: var(--sp-3); }
  .small { font-size: var(--fs-small); }
  .muted { color: var(--muted); }
  .group { display: block; padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  .group > summary { cursor: pointer; list-style: none; min-width: 0; min-height: 32px; padding: 4px 0; flex-wrap: nowrap; white-space: nowrap; }
  .group > summary::-webkit-details-marker { display: none; }
  .group > summary::before { content: "▸"; color: var(--muted); width: 12px; display: inline-block; transition: transform 0.15s; }
  .group[open] > summary::before { transform: rotate(90deg); }
  .group > summary:hover { background: #ffffff04; border-radius: 4px; }
  .group > summary h2 { flex: none; }
  .group > :global(:not(summary, datalist)) { margin-top: 10px; }
  .state { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .state.connected { color: var(--good); }
  .state.failed, .failed { color: var(--bad); }
  .row :global(input.port) { width: 150px; }
  .showing { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .name { display: inline-flex; align-items: baseline; gap: 6px; max-width: 100%; }
  .name small { color: var(--muted); font-size: 11px; }
  .name b { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name span { color: var(--accent); font-weight: 700; }
  .name:disabled { opacity: 1; cursor: default; }
  .name:disabled span { color: var(--good); }
  .headers { display: grid; gap: 6px; padding: 8px 10px; border: 1px dashed var(--line); border-radius: 8px; }
  .headers label b { min-width: 140px; font-weight: 600; overflow-wrap: anywhere; }
  /* Delete stays at the end of the first line, however the rest wraps. */
  .rule { display: flex; align-items: flex-start; gap: 8px; padding: 8px 0 8px 8px; border-top: 1px solid var(--line); border-left: 3px solid transparent; }
  .rule.now { border-left-color: var(--good); }
  .rule > .delete, .rule > .now-tag { flex: none; }
  .rule > .now-tag { margin-top: 6px; }
  .what { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .what :global(select) { max-width: 160px; }
  .what > :global(input[list]) { flex: 1 1 110px; max-width: 240px; }
  .arrow { color: var(--muted); }
  /* Its place is kept in every row, so nothing moves as the rules take turns. */
  .now-tag { font-size: 11px; padding: 1px 7px; border: 1px solid var(--good); border-radius: 10px; color: var(--good); cursor: help; visibility: hidden; }
  .rule.now > .now-tag { visibility: visible; }
</style>
