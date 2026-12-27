<script lang="ts">
  // Ready for service? A quick look before a service, as scripts/ready-for-service.sh does from Terminal. It only
  // looks: nothing here changes the lights, the show or the Mac.
  import Modal from "./Modal.svelte";
  import type * as api from "./api";
  import { app } from "./app.svelte";
  import { weekdays } from "./clock";
  import { askMac, ready, readyLines } from "./ready.svelte";
  import { t, tn } from "./i18n.svelte";
  import PlanDialog from "./PlanDialog.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let mac = $state<api.ServiceCheck | null>(null);
  $effect(() => {
    askMac().then((found) => (mac = found));
  });
  let checking = $state(false);
  const days = weekdays();
  const toggle = (day: number) => ready.change({ days: ready.plan.days.includes(day) ? ready.plan.days.filter((d) => d !== day) : [...ready.plan.days, day].sort() });

  const lines = $derived(readyLines(mac));
  const bad = $derived(lines.filter((l) => l.tone === "bad").length);
</script>

<Modal title={t("ready.title")} width={560} submit={t("ready.done")} cancel={false} onsubmit={onclose} {onclose}>
  <p class="muted">{t("ready.intro")}</p>
  <ul class="checks" aria-live="polite">
    {#each lines as line, i (i)}
      <li class={line.tone}><b aria-hidden="true">{line.tone === "good" ? "✓" : line.tone === "bad" ? "!" : "·"}</b><span>{line.text}</span></li>
    {/each}
    {#if !mac}<li class="note"><b aria-hidden="true">·</b><span>{t("ready.looking")}</span></li>{/if}
  </ul>
  {#if mac}<p class={bad ? "warn" : "good"}><b>{bad ? tn("ready.toLookAt", bad) : t("ready.allGood")}</b></p>{/if}
  <div class="row"><button type="button" onclick={() => { onclose(); app.showCheck = true; }}>{t("check.open")}</button><span class="muted small">{t("check.openHint")}</span></div>
  {#if app.status.proPresenter.link === "connected" && app.show.proPresenter.rules.length}
    <div class="row"><button type="button" onclick={() => (checking = true)}>{t("plan.open")}</button><span class="muted small">{t("plan.hint")}</span></div>
  {/if}
  <p class="muted small">{t("ready.then")}</p>
  <div class="itself">
    <label class="row"><input type="checkbox" checked={ready.plan.on} onchange={(e) => ready.change({ on: e.currentTarget.checked })} /> <b>{t("ready.byItself")}</b></label>
    {#if ready.plan.on}
      <div class="row">
        <input type="time" aria-label={t("clock.time")} value={ready.plan.at} onchange={(e) => { const at = e.currentTarget.value; if (at) ready.change({ at: at.slice(0, 5) }); }} />
        {#each days as d (d.day)}
          <button type="button" class={["day", { on: ready.plan.days.includes(d.day) }]} aria-pressed={ready.plan.days.includes(d.day)} aria-label={d.long} title={d.long} onclick={() => toggle(d.day)}>{d.short}</button>
        {/each}
      </div>
      {#if !ready.plan.days.length}<p class="small warn"><b>{t("ready.pickDays")}</b></p>{/if}
    {/if}
    <p class="muted small">{t("ready.byItselfHelp")}</p>
  </div>
</Modal>

{#if checking}<PlanDialog onclose={() => (checking = false)} />{/if}

<style>
  .checks { list-style: none; margin: 8px 0; padding: 0; display: grid; gap: 6px; }
  .checks li { display: grid; grid-template-columns: 22px 1fr; align-items: start; gap: 6px; }
  .checks b { text-align: center; border-radius: 50%; font-size: 13px; line-height: 20px; height: 20px; }
  .good b { color: var(--good); }
  .bad b { color: #111; background: #ffb84d; }
  .note b { color: var(--muted, #8a929c); }
  .itself { display: grid; gap: 6px; border-top: 1px solid var(--line); padding-top: 10px; }
  .itself p { margin: 0; }
  .day { padding: 4px 8px; min-height: 0; }
  .day.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 18%, transparent); }
  p.good b { color: var(--good); }
  p.warn b { color: #ffb84d; }
</style>
