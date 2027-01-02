<script lang="ts">
  // Remote › Set times: "every week on this day at 9:30, start WALK IN", by the Mac's clock.
  import type { ClockTime } from "./api";
  import ActionEditor from "./ActionEditor.svelte";
  import { app } from "./app.svelte";
  import { moment, weekdays } from "./clock";
  import { t, tn } from "./i18n.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();

  const settings = $derived(app.show.clock);
  const next = $derived(app.status.clock.next);
  const days = $derived(weekdays());

  const change = (i: number, part: Partial<ClockTime>) => app.edit((s) => Object.assign(s.clock.times[i], part));
  const today = () => {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  };
  const past = (time: ClockTime) => !!time.date && new Date(`${time.date}T${time.at}`).getTime() < Date.now();
  const toggle = (i: number, day: number) =>
    app.edit((s) => {
      const time = s.clock.times[i];
      time.days = time.days.includes(day) ? time.days.filter((d) => d !== day) : [...time.days, day].sort();
    });
  /** Without a day yet, so that nothing starts while it is still being set up. The first one turns set times on. */
  const add = () =>
    app.edit((s) => {
      const scene = s.scenes[0]?.id;
      if (!s.clock.times.length) s.clock.enabled = true;
      s.clock.times.push({ at: "09:00", days: [], action: scene ? { do: "fireScene", scene, fade: null } : { do: "go" } });
    });
</script>

<details class="group" data-section="clock" bind:open>
  <summary class="row">
    <h2>{t("clock.title")}</h2>
    <span class={["state", { on: settings.enabled && next }]}>{!settings.enabled ? t("remote.off") : next ? t("clock.next", { when: moment(next.at) }) : t("clock.nothing")}</span>
    <span class="muted small">{tn("clock.count", settings.times.length)}</span>
  </summary>
  <p class="muted small">{t("clock.intro")}</p>
  <label class="row"><input type="checkbox" checked={settings.enabled} onchange={(e) => { const enabled = e.currentTarget.checked; app.edit((s) => (s.clock.enabled = enabled)); }} /> {t("clock.on")}</label>
  {#each settings.times as time, i (i)}
    <div class={["time", { next: next?.rows.includes(i) }]}>
      <div class="what">
        <input type="time" aria-label={t("clock.time")} value={time.at} onchange={(e) => { const at = e.currentTarget.value; if (at) change(i, { at: at.slice(0, 5) }); }} />
        <select aria-label={t("clock.date")} value={time.date ? "once" : "weekly"} onchange={(e) => change(i, { date: e.currentTarget.value === "once" ? today() : undefined })}>
          <option value="weekly">{t("clock.weekly")}</option>
          <option value="once">{t("clock.once")}</option>
        </select>
        {#if time.date}
          <input type="date" aria-label={t("clock.date")} value={time.date} onchange={(e) => { const date = e.currentTarget.value; if (date) change(i, { date }); }} />
        {:else}
          <div class="days">
            {#each days as d (d.day)}
              <button class={{ on: time.days.includes(d.day) }} aria-pressed={time.days.includes(d.day)} aria-label={d.long} title={d.long} onclick={() => toggle(i, d.day)}>{d.short}</button>
            {/each}
          </div>
        {/if}
        <div class="does"><span class="arrow" aria-hidden="true">→</span>
          <ActionEditor numbers={false} action={time.action} onchange={(action) => change(i, { action })} /></div>
        {#if !time.date && !time.days.length}<p class="small warn">{t("clock.noDay")}</p>{:else if past(time)}<p class="small muted">{t("clock.past")}</p>{/if}
      </div>
      <button class="quiet delete" onclick={() => app.edit((s) => s.clock.times.splice(i, 1))}>{t("clock.delete")}</button>
    </div>
  {/each}
  <div class="row"><button onclick={add}>{t("clock.add")}</button></div>
  {#if settings.enabled && settings.times.length && app.show.proPresenter.enabled}<p class="muted small">{t("clock.both")}</p>{/if}
</details>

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
  .group > :global(:not(summary)) { margin-top: 10px; }
  .state { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .state.on { color: var(--good); }
  .time { display: flex; align-items: flex-start; gap: 8px; padding: 8px 0 8px 8px; border-top: 1px solid var(--line); border-left: 3px solid transparent; }
  .time.next { border-left-color: var(--good); }
  .time > .delete { flex: none; }
  .what { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .what > p { flex-basis: 100%; margin: 0; }
  .what :global(select) { max-width: 180px; }
  .days { display: flex; flex-wrap: wrap; gap: 4px; }
  .days button { min-width: 44px; padding-inline: 6px; }
  .does { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .arrow { color: var(--muted); }
  .warn { color: var(--accent); }
</style>
