<script lang="ts">
  // Live > Edit buttons > Cues from a past service…: what was started on a day, in order, and the ticked ones become the cue
  // list. Nothing changes until the button is pressed, and Undo brings the old list back.
  import * as api from "./api";
  import { app, newId } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { locale, t, tn } from "./i18n.svelte";
  import { pastRows, type Past } from "./pastCues";
  import { fromPlaylist } from "./playlistCues";

  let { onclose }: { onclose: () => void } = $props();

  let days = $state.raw<api.PastDay[] | null>(null);
  let date = $state("");
  let rows = $state<Past[]>([]);
  let from = $state("");
  let until = $state("");
  let replace = $state(true);

  /** "09:05", as a time field has it. */
  const clock = (at: number) => { const d = new Date(at * 1000); return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`; };
  const said = (at: number) => new Date(at * 1000).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });
  const day = (d: api.PastDay) => `${new Date(`${d.date}T12:00`).toLocaleDateString(locale(), { weekday: "long", month: "long", day: "numeric" })} · ${tn("pastCues.scenes", d.starts.length)}`;
  function choose(to: string) {
    date = to;
    const starts = days?.find((d) => d.date === to)?.starts ?? [];
    rows = pastRows(app.show, starts);
    from = starts.length ? clock(starts[0]!.at) : "";
    until = starts.length ? clock(starts[starts.length - 1]!.at) : "";
  }
  $effect(() => {
    void app.attempt(api.pastDays).then((found) => {
      days = found ?? [];
      choose(days[0]?.date ?? "");
    });
  });
  // The wrong way round shows all: a slip, or the hour that comes twice when the clocks go back.
  const within = $derived(from && until && from > until ? rows : rows.filter((r) => (!from || clock(r.at) >= from) && (!until || clock(r.at) <= until)));
  const count = $derived(within.filter((r) => r.use && r.scene && r.name.trim()).length);

  async function make() {
    const chosen = $state.snapshot(within).map((r) => ({ ...r, name: r.name.trim() })).filter((r) => r.name);
    const { cues } = fromPlaylist(app.show, chosen, { replace, follow: false }, newId);
    await app.edit((s) => (s.cues = cues));
    onclose();
  }
</script>

<Modal title={t("pastCues.title")} width={640} submit={tn("playlistCues.submit", count)} disabled={!count} {onclose} onsubmit={make}>
  {#if days?.length}
    <p class="muted small">{t("pastCues.intro")}</p>
    <div class="row">
      <select class="grow" aria-label={t("pastCues.day")} value={date} onchange={(e) => choose(e.currentTarget.value)}>
        {#each days as d (d.date)}<option value={d.date}>{day(d)}</option>{/each}
      </select>
      <label class="row">{t("pastCues.from")} <input type="time" bind:value={from} /></label>
      <label class="row">{t("pastCues.until")} <input type="time" bind:value={until} /></label>
    </div>
    <div class="rows">
      {#each within as row (row)}
        <div class={["line", { off: !row.use }]}>
          <label><input type="checkbox" aria-label={row.name} checked={row.use} disabled={!row.scene} onchange={(e) => (row.use = e.currentTarget.checked)} /> <span>{said(row.at)}</span></label>
          <input aria-label={t("live.cueName")} value={row.name} oninput={(e) => (row.name = e.currentTarget.value)} />
          <select aria-label={t("playlistCues.sceneFor", { name: row.name })} value={row.scene} onchange={(e) => { row.scene = e.currentTarget.value; row.use = !!row.scene; }}>
            {#if !row.scene}<option value="">{t("pastCues.gone")}</option>{/if}
            {#each app.show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
        </div>
      {/each}
    </div>
    {#if app.show.cues.length}
      <label class="row">{t("playlistCues.oldList")}
        <select value={replace ? "replace" : "add"} onchange={(e) => (replace = e.currentTarget.value === "replace")}>
          <option value="replace">{t("playlistCues.replace")}</option>
          <option value="add">{t("playlistCues.add")}</option>
        </select></label>
      {#if replace}<p class="muted small">{t("playlistCues.kept")}</p>{/if}
    {/if}
  {:else if days}
    <p>{t("pastCues.none")}</p>
  {/if}
</Modal>

<style>
  .rows { display: grid; gap: 4px; }
  .line { display: grid; grid-template-columns: 110px minmax(0, 1fr) 170px; gap: 12px; align-items: center; }
  .line label { display: flex; gap: 10px; align-items: center; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .line select { min-width: 0; }
  .line.off input:not([type="checkbox"]), .line.off label span { color: var(--muted); }
</style>
