<script lang="ts">
  // Live: one line saying what starts next by the clock, so that nobody is surprised by it, with a button to leave it out this
  // once. Only there once a time is set.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { moment, named } from "./clock";
  import { t } from "./i18n.svelte";

  const settings = $derived(app.show.clock);
  const next = $derived(settings.enabled ? app.status.clock.next : null);
  const what = $derived((next?.rows ?? []).map((row) => settings.times[row]).filter(Boolean).map((time) => named(time.action)).join(", "));

  let now = $state(Date.now());
  $effect(() => {
    if (!next) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(timer);
  });
  const minutes = $derived(next ? Math.max(1, Math.ceil((next.at * 1000 - now) / 60_000)) : 0);
  const byHand = $derived(!!app.live?.byHand);
  const soon = $derived(!!next && !next.skipped && !byHand && minutes <= 10);
</script>

{#if settings.times.length}
  <div class={["bar", { off: !next || next.skipped || byHand, soon }]}>
    <label title={t("clock.intro")}><input type="checkbox" checked={settings.enabled} onchange={(e) => { const enabled = e.currentTarget.checked; app.edit((s) => (s.clock.enabled = enabled), true); }} />
      {t("clock.title")}</label>
    <span class="words" role="status">
      {#if !settings.enabled}<span>{t("clock.off")}</span>
      {:else if !next}<span>{t("clock.nothing")}</span>
      {:else}<span>{moment(next.at)}</span><b class={{ skipped: next.skipped || byHand }}>→ {what}</b>{#if byHand}<small>{t("hand.wont")}</small>{:else if next.skipped}<small>{t("clock.skipped")}</small>{:else if minutes <= 60}<small>{t("clock.minutes", { n: minutes })}</small>{/if}{/if}
    </span>
    {#if next}<button onclick={() => app.attempt(() => api.clockSkip(next.at, !next.skipped))}>{next.skipped ? t("clock.unskip") : t("clock.skip")}</button>{/if}
    {#if !app.service}<button class="quiet" onclick={() => app.openRemoteSection("clock")}>{t("clock.open")}</button>{/if}
  </div>
{/if}

<style>
  /* Always one line, like ProPresenter's: the scene buttons below must not move while someone reaches for one. */
  .bar { display: flex; align-items: center; gap: 12px; margin: 0 0 12px; padding: 6px 10px; border: 1px solid var(--line); border-left: 3px solid var(--good); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  .bar.off { border-left-color: var(--line); }
  .bar.soon { border-color: var(--accent); }
  label { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .words { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 6px; color: var(--muted); white-space: nowrap; }
  .words > * { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .words > small, .words > span { flex: none; }
  .words b { color: var(--text); font-weight: 600; }
  .words .skipped { text-decoration: line-through; color: var(--muted); }
  .soon small { color: var(--accent); }
  button { flex: none; }
</style>
