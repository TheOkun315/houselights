<script lang="ts">
  import { features, IN_SHOWS } from "../features.svelte";
  import * as api from "../api";
  import { DESCRIPTION_LENGTH } from "../api";
  import type { Fixture, ImportFile, Profile, Show } from "../api";
  import { PALETTE, app, guessShape, inkOn, keepProfile, newId, numberOf, spot } from "../app.svelte";
  import { SvelteSet } from "svelte/reactivity";
  import DevicePicker from "../DevicePicker.svelte";
  import ImportDialog from "../ImportDialog.svelte";
  import LightkeyProjectDialog from "../LightkeyProjectDialog.svelte";
  import ShowImportDialog from "../ShowImportDialog.svelte";
  import { t, tn, pieces } from "../i18n.svelte";

  const COLUMNS = 16;
  const show = $derived(app.show);
  let universe = $state(1);
  let openedUniverses = $state(false);
  const showUniverses = $derived(openedUniverses || show.fixtures.some(f => (f.universe ?? 1) > 1));
  const at = (u: number, address: number) => u > 1 ? `${u}.${address}` : String(address);

  let type = $state.raw(app.profile("generic-dimmer")!);
  let picking = $state(false);
  let imported = $state.raw<ImportFile | null>();
  let name = $state("");
  let count = $state(1);
  /** Empty means the next free address. */
  let address = $state<number | null>(null);

  const size = $derived(type.channels.length);
  const free = $derived(nextFree(size * Math.max(1, count || 1)));
  /** Who uses each channel, from 0. */
  const usage = $derived.by(() => {
    const cells: Fixture[][] = Array.from({ length: 512 }, () => []);
    for (const f of show.fixtures) {
      if ((f.universe ?? 1) === universe && f.address) for (let i = 0; i < app.channels(f); i++) cells[f.address - 1 + i]?.push(f);
    }
    return cells;
  });
  const overflow = $derived(show.fixtures.filter((f) => f.address > 0 && f.address + app.channels(f) - 1 > 512));
  const issues = $derived.by(() => {
    const notes = new Map<string, { shares: boolean; text: string }[]>();
    for (const f of show.fixtures) {
      const messages: { shares: boolean; text: string }[] = [];
      if (f.address > 0) {
        const end = f.address + app.channels(f) - 1;
        for (const other of show.fixtures) {
          if (other.id === f.id || other.address <= 0 || (other.universe ?? 1) !== (f.universe ?? 1)) continue;
          const from = Math.max(f.address, other.address);
          const to = Math.min(end, other.address + app.channels(other) - 1);
          if (from <= to) messages.push({ shares: true, text: from === to ? t("patch.sharesChannel", { channel: from, name: other.name }) : t("patch.sharesChannels", { from, to, name: other.name }) });
        }
        if (end > 512) messages.push({ shares: false, text: t("patch.runsPast", { end }) });
      }
      if (messages.length) notes.set(f.id, messages);
    }
    return notes;
  });
  const clashing = $derived(new Set([...issues].filter(([, notes]) => notes.some((note) => note.shares)).map(([id]) => id)));
  const first = $derived(address ?? free);
  const last = $derived(first === null ? null : first + size * Math.min(512, Math.max(1, Math.round(count || 1))) - 1);
  const colorOf = $derived(new Map(show.fixtures.map((f, i) => [f.id, PALETTE[i % PALETTE.length]])));

  /** Lights ticked to move together. */
  const picked = new SvelteSet<string>();
  const chosen = $derived(show.fixtures.filter((f) => picked.has(f.id)));
  const allPicked = $derived(show.fixtures.length > 0 && chosen.length === show.fixtures.length);
  let lineFrom = $state<number | null>(null);
  let setupDismissed = $state(false);

  /** `by` is how far the lights move. `grab` is the channel held, counted from the light's first one. */
  let drag = $state<{ ids: string[]; lead: string; grab: number; by: number | null }>();
  const moving = $derived(show.fixtures.filter((f) => f.address && drag?.ids.includes(f.id)));
  const lead = $derived(moving.find((f) => f.id === drag?.lead));
  /** Where the dragged lights would land, as channels from 0. */
  const ghost = $derived.by(() => {
    const cells = new Set<number>();
    if (drag?.by == null) return cells;
    for (const f of moving) for (let i = 0; i < app.channels(f); i++) cells.add(f.address - 1 + drag.by + i);
    return cells;
  });

  function nextFree(length: number): number | null {
    let run = 0;
    for (let i = 0; i < 512; i++) {
      run = usage[i].length ? 0 : run + 1;
      if (run === length) return i - length + 2;
    }
    return null;
  }

  async function add() {
    const first = address ?? free;
    if (!first) return (app.problem = t("patch.noRoom"));
    const base = name.trim() || type.name.replace(/ \([^)]*\)$/, "");
    const amount = Math.min(512, Math.max(1, Math.round(count || 1)));
    const taken = show.fixtures.length;
    const done = await app.edit((s: Show) => {
      keepProfile(s, type);
      for (let i = 0; i < amount; i++) {
        const label = amount > 1 ? `${base} ${i + 1}` : base;
        s.fixtures.push({
          id: newId(label),
          name: label,
          description: "",
          profile: type.id,
          address: first + i * size,
          ...(universe > 1 ? { universe } : {}),
          ...spot(taken + i),
          followsMaster: type.channels[0].role !== "switch",
          house: false,
          shape: guessShape(`${type.manufacturer} ${type.name}`),
          upright: false,
        });
      }
    });
    if (done) [name, count, address] = ["", 1, null];
  }

  const change = (id: string, part: Partial<Fixture>) => app.edit((s) => Object.assign(s.fixtures.find((f) => f.id === id)!, part));

  /** Lights that get another model: the one clicked, with the other ticked ones of its type. */
  let swapping = $state.raw<Fixture[]>();
  let swapped = $state.raw<{ names: string; model: string; done: api.Retyped }>();
  function askModel(f: Fixture) {
    swapped = undefined;
    swapping = picked.has(f.id) ? chosen.filter((x) => x.profile === f.profile) : [f];
  }
  async function swap(to: Profile) {
    const lights = swapping ?? [];
    swapping = undefined;
    if (!lights.length || lights[0].profile === to.id) return;
    let done: api.Retyped | undefined;
    const saved = await app.load(async () => {
      const [show, result] = await api.retype(lights.map((f) => f.id), to);
      done = result;
      return show;
    });
    if (saved && done) swapped = { names: lights.length === 1 ? lights[0].name : tn("patch.swapLights", lights.length), model: to.name, done };
  }

  const toggle = (id: string, on = !picked.has(id)) => (on ? picked.add(id) : picked.delete(id));

  function press(e: PointerEvent, f: Fixture, channel: number) {
    if (e.button !== 0) return;
    if (e.shiftKey || e.metaKey) return void toggle(f.id);
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
    // A ticked light brings the other ticked ones along. Any other light moves on its own.
    universe = f.universe ?? 1;
    const ids = picked.has(f.id) ? chosen.filter(x => (x.universe ?? 1) === universe).map(x => x.id) : [f.id];
    drag = { ids, lead: f.id, grab: channel - f.address, by: null };
  }

  function over(e: PointerEvent) {
    if (!drag || !lead) return;
    const cell = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-channel]");
    if (!cell) return void (drag.by = null);
    // Stop at either end of the 512 channels, keeping the lights' spacing.
    const low = Math.min(...moving.map((f) => f.address));
    const high = Math.max(...moving.map((f) => f.address + app.channels(f) - 1));
    const wanted = Number(cell.dataset.channel) - drag.grab - lead.address;
    drag.by = Math.max(1 - low, Math.min(512 - high, wanted));
  }

  function drop() {
    const by = drag?.by;
    const ids = new Set(moving.map((f) => f.id));
    drag = undefined;
    if (by) app.edit((s) => s.fixtures.forEach((f) => ids.has(f.id) && (f.address += by)));
  }

  /** Puts the ticked lights one after another, in address order, from `first`. */
  async function lineUp(first: number | null) {
    if (!first || first < 1) return (app.problem = t("patch.typeFirst"));
    if (new Set(chosen.map(f => f.universe ?? 1)).size > 1) return (app.problem = t("patch.oneUniverse"));
    const order = [...chosen].sort((a, b) => (a.address || 999) - (b.address || 999));
    const total = order.reduce((n, f) => n + app.channels(f), 0);
    if (first + total - 1 > 512) return (app.problem = t("patch.tooMany", { total, most: 513 - total }));
    const places = new Map<string, number>();
    let next = first;
    for (const f of order) places.set(f.id, next), (next += app.channels(f));
    if (await app.edit((s) => s.fixtures.forEach((f) => places.has(f.id) && (f.address = places.get(f.id)!)))) lineFrom = null;
  }
</script>

<svelte:window onpointermove={over} onpointerup={drop} onkeydown={(e) => e.key === "Escape" && !drag && picked.clear()} />

<div class={["layout", { dragging: drag }]}>
  <section class="panel">
    {#if !show.fixtures.length && !setupDismissed}
      <div class="open-show-card">
        <div class="row"><h2 class="grow">{t("welcome.title")}</h2><button class="quiet" aria-label={t("patch.dismissHelp")} onclick={() => setupDismissed = true}>{t("patch.dismiss")}</button></div>
        <p>{t("patch.openHelp")}</p>
        <div class="row"><button class="primary" onclick={() => app.menu("open")}>{t("patch.openShow")}</button><button onclick={() => app.menu("new")}>{t("patch.createShow")}</button></div>
        {#if app.status.file.recent.length}
          <div class="recent-shows"><span>{t("patch.recentShows")}</span>{#each app.status.file.recent as recent, i}<button class="quiet" title={recent.path} onclick={() => app.menu(`recent:${i}`)}>{recent.name}</button>{/each}</div>
        {/if}
        <div class="other"><p>{t("welcome.import")}</p><button onclick={async () => (imported = await app.readImport())}>{t("patch.importLights")}</button></div>
        <div class="other"><p>{t("welcome.example")}</p><button onclick={() => app.menu("example")}>{t("welcome.openExample")}</button></div>
        {#if IN_SHOWS.some((which) => !features.on(which))}<div class="other"><p>{t("welcome.more")}</p><button onclick={() => (app.settings = true)}>{t("welcome.tools")}</button></div>{/if}
        <p class="muted small">{#each pieces("patch.afterOpening") as p}{#if p.slot === "monitor"}<button class="quiet inline" onclick={() => app.tab = "Monitor"}>{t("patch.monitor")}</button>{:else}{p.text}{/if}{/each}</p>
      </div>
    {/if}
    {#if showUniverses}
      <label>{t("patch.universe")} <select bind:value={universe}>{#each [1, 2, 3, 4] as u}<option value={u}>{u}</option>{/each}</select></label>
    {:else}
      <button class="quiet universes" onclick={() => openedUniverses = true}>{t("patch.universes")}</button>
    {/if}
    <form class="add" onsubmit={(e) => { e.preventDefault(); add(); }}>
      <div class="field type"><span>{t("patch.deviceType")}</span>
        <div class="row">
          <button type="button" class="grow pick" onclick={() => (picking = true)}><span>{type.manufacturer}: {type.name}</span><small>{t("patch.channelsShort", { size })}</small></button>
          <button type="button" onclick={async () => (imported = await app.readImport())}>{t("patch.importLights")}</button>
        </div>
      </div>
      <label class="field"><span>{t("patch.name")}</span><input bind:value={name} placeholder={type.name} /></label>
      <label class="field"><span>{t("patch.howMany")}</span><input type="number" min="1" max="512" bind:value={count} /></label>
      <label class="field"><span>{t("patch.firstAddress")}</span><input type="number" min="1" max="512" bind:value={address} placeholder={free ? String(free) : t("patch.full")} /></label>
      <button class="primary">{t("patch.add")}</button>
      {#if first !== null && last !== null}<small class="placement">{t(address === null ? "patch.takesFirstFree" : "patch.takes", { from: at(universe, first), to: at(universe, last) })}</small>{/if}
      <p class="address-help">{t("patch.addressHelp")}</p>
    </form>
    <p class="muted small table-help">{t("patch.tableHelp")}</p>
    <p class="muted small flag-help">{#each pieces("patch.flagHelp") as p}{#if p.slot === "houseLight"}<b>{t("patch.houseLightLabel")}</b>{:else if p.slot === "master"}<b>{t("patch.masterLabel")}</b>{:else}{p.text}{/if}{/each}</p>
    {#if show.fixtures.length && !show.fixtures.some((f) => f.house)}<p class="house-warning" role="status">{t("patch.houseWarning")}</p>{/if}
    {#if chosen.length}
      <form class="picked row" onsubmit={(e) => { e.preventDefault(); lineUp(lineFrom); }}>
        <span class="grow">{#each pieces("patch.tickedHint") as p}{#if p.slot === "ticked"}<b>{t("patch.ticked", { count: chosen.length })}</b>{:else}{p.text}{/if}{/each}</span>
        <label class="row">{t("patch.lineUpFrom")} <input type="number" min="1" max="512" bind:value={lineFrom} placeholder={String(Math.min(...chosen.map((f) => f.address || 512)))} aria-label={t("patch.firstTicked")} /></label>
        <button>{t("patch.lineUp")}</button>
        <button type="button" class="quiet" onclick={() => picked.clear()}>{t("patch.untickAll")}</button>
      </form>
    {/if}
    {#if clashing.size || overflow.length}<p class="clash" role="status">{#if clashing.size && overflow.length}{t("patch.clashBoth", { sharing: t("patch.sharing", { count: clashing.size }), overflow: tn("patch.overflow", overflow.length) })}{:else if clashing.size}{t("patch.sharing", { count: clashing.size })}{:else}{tn("patch.overflow", overflow.length)}{/if}</p>{/if}
    {#if swapped}
      <div class="row swapped" role="status">
        <span class="grow">{t("patch.swapped", { names: swapped.names, model: swapped.model, scenes: swapped.done.scenes, presets: swapped.done.presets })}
          {#if swapped.done.lost.length}{t("patch.swapLost", { channels: swapped.done.lost.join(", ") })}{/if}</span>
        <button class="quiet" onclick={() => (swapped = undefined)}>{t("patch.dismiss")}</button>
      </div>
    {/if}
    <div class="scroll">
      <table>
        <thead><tr><th><input type="checkbox" aria-label={t("patch.tickAll")} title={t("patch.tickAllTitle")} checked={allPicked} indeterminate={chosen.length > 0 && !allPicked} onchange={(e) => (e.currentTarget.checked ? show.fixtures.forEach((f) => picked.add(f.id)) : picked.clear())} /></th><th></th>{#if showUniverses}<th>{t("patch.universe")}</th>{/if}<th>{t("patch.address")}</th><th>{t("patch.name")}</th><th>{t("patch.descriptionAndType")}</th><th title={t("patch.houseLightTitle")}>{t("patch.houseLight")}<br /><small>{t("patch.panicTarget")}</small></th><th title={t("patch.masterTitle")}>{t("patch.master")}<br /><small>{t("patch.followsMaster")}</small></th><th></th></tr></thead>
        <tbody>
          {#each show.fixtures as f (f.id)}
            <tr class={{ ticked: picked.has(f.id), problem: issues.has(f.id) }}>
              <td><input type="checkbox" aria-label={t("patch.tick", { name: f.name })} checked={picked.has(f.id)} onchange={(e) => toggle(f.id, e.currentTarget.checked)} /></td>
              <td>
                <button class="handle" style:background={colorOf.get(f.id)} aria-label={t("patch.dragToGrid", { name: f.name })} title={t("patch.dragToGridTitle")} onpointerdown={(e) => press(e, f, f.address)}></button>
              </td>
              {#if showUniverses}<td><select aria-label={t("patch.universeOf", { name: f.name })} value={f.universe ?? 1} onchange={(e) => change(f.id, { universe: Number(e.currentTarget.value) })}>{#each [1, 2, 3, 4] as u}<option value={u}>{u}</option>{/each}</select></td>{/if}
              <td class="address"><input class={{ bad: issues.has(f.id) }} type="number" min="0" max="512" aria-label={t("patch.addressOf", { name: f.name })} value={f.address} onchange={(e) => change(f.id, { address: Math.round(numberOf(e) ?? 0) })} /><small class="range">{f.address > 0 ? `${at(f.universe ?? 1, f.address)}-${at(f.universe ?? 1, f.address + app.channels(f) - 1)}` : t("patch.unpatched")}</small>{#if issues.has(f.id)}<small class="issue">{#each issues.get(f.id) ?? [] as note}<span>{note.text}</span>{/each}</small>{/if}</td>
              <td><input class="name" aria-label={t("patch.name")} value={f.name} onchange={(e) => change(f.id, { name: e.currentTarget.value.trim() || f.name })} /></td>
              <td class="describe"><input aria-label={t("patch.descriptionOf", { name: f.name })} maxlength={DESCRIPTION_LENGTH} placeholder={t("patch.whatItLights")} value={f.description} onchange={(e) => change(f.id, { description: e.currentTarget.value.trim() })} /><small class="muted"><button class="quiet model" title={t("patch.swapHint")} aria-label={t("patch.swapOf", { name: f.name, model: app.profile(f.profile)?.name ?? "" })} onclick={() => askModel(f)}>{app.profile(f.profile)?.name}</button>{#if f.outOfOrder} · <b class="broken">{t("patch.outOfOrder")}</b>{/if}</small></td>
              <td><input type="checkbox" aria-label={t("patch.isHouse", { name: f.name })} checked={f.house} onchange={(e) => change(f.id, { house: e.currentTarget.checked })} /></td>
              <td><input type="checkbox" aria-label={t("patch.followsTheMaster", { name: f.name })} checked={f.followsMaster} onchange={(e) => change(f.id, { followsMaster: e.currentTarget.checked })} /></td>
              <td><button class="quiet delete" aria-label={t("patch.delete", { name: f.name })} title={t("patch.delete", { name: f.name })} onclick={() => (picked.delete(f.id), app.edit((s) => (s.fixtures = s.fixtures.filter((x) => x.id !== f.id))))}>✕</button></td>
            </tr>
          {:else}
            <tr><td colspan="8" class="empty">{t("patch.empty")}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <section class="panel">
    <div class="row"><h2 class="grow">{universe > 1 ? t("patch.dmxChannelsUniverse", { universe }) : t("patch.dmxChannels")}</h2><span class="muted small">{t("patch.dragHint")}</span></div>
    <div class="cells" style:--columns={COLUMNS}>
      {#each usage as users, i (i)}
        {const f = $derived(users[0])}
        {const start = $derived(f?.address === i + 1)}
        <div
          role="presentation"
          data-channel={i + 1}
          class={{ used: f, start, clashes: users.length > 1, ghost: ghost.has(i), ticked: users.some((u) => picked.has(u.id)) }}
          style:--color={f && colorOf.get(f.id)}
          style:--ink={f && inkOn(colorOf.get(f.id)!)}
          title={users.length ? t("patch.cellUsers", { channel: i + 1, users: users.map((u) => t(u.description ? "patch.cellUserWithDescription" : "patch.cellUser", { name: u.name, description: u.description, channelName: String(app.profile(u.profile)?.channels[i + 1 - u.address]?.name) })).reduce((all, one) => t("patch.and", { first: all, second: one })) }) : t("patch.cellFree", { channel: i + 1 })}
          onpointerdown={(e) => f && press(e, f, i + 1)}
        >{i + 1}</div>
      {/each}
    </div>
  </section>
</div>

{#if picking}<DevicePicker chosen={type.id} onclose={() => (picking = false)} onpick={(p) => ((type = p), (picking = false))} />{/if}
{#if swapping}<DevicePicker chosen={swapping[0]?.profile} title={t("patch.swapTitle", { name: swapping.length === 1 ? swapping[0].name : tn("patch.swapLights", swapping.length) })} help={t("patch.swapHelp")} onpick={swap} onclose={() => (swapping = undefined)} />{/if}
{#if imported?.kind === "list"}<ImportDialog source={imported.source} found={imported.list} onclose={() => (imported = null)} />{/if}
{#if imported?.kind === "project"}<LightkeyProjectDialog name={imported.name} project={imported.project} onclose={() => (imported = null)} />{/if}
{#if imported?.kind === "show"}<ShowImportDialog name={imported.name} show={imported.show} onclose={() => (imported = null)} />{/if}

<style>
  .model { display: inline; min-height: 0; padding: 0; font: inherit; color: inherit; text-align: left; text-decoration: underline dotted; text-underline-offset: 3px; }
  .swapped { padding: 8px 10px; border: 1px solid var(--line); border-radius: 8px; }
  .broken { color: #ffb84d; font-weight: 600; }
  .other { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 14px; align-items: center; border-top: 1px solid var(--line); padding-top: 10px; }
  .layout { display: grid; grid-template-columns: 1fr 440px; gap: var(--sp-5); min-height: 0; }
  section { display: flex; flex-direction: column; gap: 10px; }
  .add { display: grid; grid-template-columns: 1fr 74px 96px auto; gap: 10px; align-items: end; padding-bottom: 12px; border-bottom: 1px solid var(--line); }
  .type { grid-column: 1 / -1; }
  .placement { grid-column: 1 / -1; color: var(--muted); }
  .address-help { grid-column: 1 / -1; margin: 0; color: var(--muted); font-size: 12px; }
  .table-help, .flag-help { margin: 0; }
  .house-warning { margin: 0; color: #e5a14d; font-size: 12px; }
  th small { color: var(--muted); font-weight: 400; white-space: normal; }
  .open-show-card { display: grid; gap: 8px; padding: 14px; border: 1px solid var(--accent); border-radius: 8px; background: var(--raised); }
  .open-show-card h2, .open-show-card p { margin: 0; }
  .open-show-card p { font-size: 13px; }
  .recent-shows { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 12px; }
  .recent-shows span { color: var(--muted); }
  .inline { min-height: 0; padding: 0 2px; text-decoration: underline; }
  .pick { display: flex; justify-content: space-between; text-align: left; }
  .pick small { color: var(--muted); }
  td input[type="number"] { width: 74px; }
  td input:not([type]) { width: 100%; }
  td input.name { width: 64px; }
  td.describe { width: 100%; }
  td.describe small { display: block; margin-top: 2px; font-size: 11px; }
  .handle { width: 20px; min-height: 20px; padding: 0; cursor: grab; }
  .bad { border-color: var(--bad) !important; }
  .clash { color: var(--bad); }
  tr.problem { box-shadow: inset 3px 0 0 var(--bad); }
  td.address { min-width: 180px; }
  td.address small { display: block; margin-top: 3px; }
  .range { color: var(--muted); white-space: nowrap; }
  .issue { color: var(--bad); font-size: 11px; line-height: 1.3; }
  .issue span { display: block; }
  .cells { display: grid; flex: 1; min-height: 0; grid-template-columns: repeat(var(--columns), 1fr); grid-auto-rows: 1fr; gap: 2px; }
  .cells div { min-height: 0; overflow: hidden; border-radius: 3px; background: #17191c; color: #87909b; font-size: 10px; display: grid; place-items: center; font-variant-numeric: tabular-nums; }
  .cells .used { background: color-mix(in srgb, var(--color) 55%, #1e2125); color: #fff; cursor: grab; }
  .cells .start { background: var(--color); color: var(--ink); font-weight: 700; }
  .cells .clashes { background: repeating-linear-gradient(45deg, #e5484d 0 4px, #7c2427 4px 8px); color: #fff; }
  .cells .ticked { box-shadow: inset 0 -3px 0 var(--accent); }
  tr.ticked { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .picked { gap: 10px; padding: 8px 10px; border-radius: 6px; background: var(--raised); }
  .picked label { gap: 6px; white-space: nowrap; }
  .picked input { width: 74px; }
  .cells .ghost { outline: 2px solid #fff; outline-offset: -1px; }
  .dragging { cursor: grabbing; }
  .universes { align-self: flex-start; border-color: var(--line); }
  tbody tr { border-bottom: 1px solid #ffffff08; }
  tbody tr:hover { background: #ffffff04; }
  td { padding-top: 5px; padding-bottom: 5px; }
</style>
