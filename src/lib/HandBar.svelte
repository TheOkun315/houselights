<script lang="ts">
  // Live: holds everything that changes the lights by itself, for a talk that runs long, and says what changed them last
  // when nobody at this Mac did. Only there when something here can.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { locale, message, t } from "./i18n.svelte";

  const show = $derived(app.show);
  const on = $derived(!!app.live?.byHand);
  let now = $state(Date.now());
  const last = $derived(app.status.lastChange);
  $effect(() => {
    if (!last) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 60_000);
    return () => clearInterval(timer);
  });
  /** After an hour it explains nothing that anyone still wonders about. */
  const recent = $derived(last && now - last.time < 3_600_000 ? last : undefined);
  const automatic = $derived(
    (show.clock.enabled && show.clock.times.length > 0) ||
      show.proPresenter.enabled ||
      show.cues.some((c) => c.follow != null) ||
      (show.midi.enabled && show.midi.mappings.length > 0),
  );
  const time = (at: number) => new Date(at).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });
  const from = $derived(recent && t("remote.logFrom", { time: time(recent.time), from: message(recent.from) }));
</script>

{#if on || automatic || recent}
  <div class={["bar", { on }]}>
    <label title={t("hand.hint")}><input type="checkbox" checked={on} onchange={(e) => { const box = e.currentTarget, wanted = box.checked; void app.attempt(() => api.onlyByHand(wanted)).finally(() => setTimeout(() => (box.checked = !!app.live?.byHand), 300)); }} />
      {t("hand.title")}</label>
    <span class="words" role="status">{#if on}<b>{t("hand.on")}</b>{:else if !recent}<span>{t("hand.off")}</span>{/if}</span>
    {#if recent && from}<span class="last" title={`${t("hand.last")}: ${from} · ${message(recent.message)} · ${message(recent.result)}`}>{t("hand.last")}: {from} · <b>{message(recent.result)}</b></span>{/if}
  </div>
{/if}

<style>
  /* Always one line: the scene buttons below must not move while someone reaches for one. */
  .bar { display: flex; align-items: center; gap: 12px; margin: 0 0 12px; padding: 6px 10px; border: 1px solid var(--line); border-left: 3px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  .bar.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 16%, transparent); }
  label { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .words, .last { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .words { flex: 1 1 auto; }
  .words b { color: var(--text); font-weight: 600; }
  .on .words { flex-shrink: 0; }
  .last { flex: 0 1 auto; }
  .last b { color: var(--text); font-weight: 500; }
</style>
