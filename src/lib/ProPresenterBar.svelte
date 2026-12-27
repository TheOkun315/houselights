<script lang="ts">
  // Live: one line saying what the lights are following in ProPresenter, with a switch to stop and a button to catch up.
  // Only there once it is set up.
  import { app } from "./app.svelte";
  import { message, t } from "./i18n.svelte";

  const settings = $derived(app.show.proPresenter);
  const link = $derived(app.status.proPresenter);
  const names = $derived(
    [link.showing.header, link.showing.item || link.showing.presentation, link.showing.group, link.showing.label].map((n) => n.trim()).filter(Boolean),
  );
  const rule = $derived(link.rule === null ? undefined : settings.rules[link.rule]);
  const scene = $derived(rule?.action.do === "fireScene" ? app.show.scenes.find((s) => rule.action.do === "fireScene" && s.id === rule.action.scene) : undefined);
  /** The scene that fits is not on: someone chose another, or it was showing before LightUsher started. */
  const behind = $derived(scene && !app.live?.scenes.includes(scene.id));
</script>

{#if settings.enabled || settings.rules.length}
  <div class={["bar", { off: !settings.enabled || app.live?.byHand, failed: link.link === "failed" }]}>
    <label title={t("proPresenter.followHint")}><input type="checkbox" checked={settings.enabled} onchange={(e) => { const enabled = e.currentTarget.checked; app.edit((s) => (s.proPresenter.enabled = enabled), true); }} />
      {t("proPresenter.follow")}</label>
    <span class="words" role="status" title={link.problem ? message(link.problem) : names.join(" › ")}>
      {#if !settings.enabled}<span>{t("proPresenter.barOff")}</span>
      {:else if link.link === "failed"}<span>{t("proPresenter.barLost")} <small>{message(link.problem ?? "")}</small></span>
      {:else if link.link !== "connected"}<span>{t("proPresenter.looking")}</span>
      {:else if names.length}<span>{names.join(" › ")}</span>{#if scene}<b>→ {scene.name}</b>{:else if !rule}<small>{t("proPresenter.noRuleFits")}</small>{/if}
      {:else}<span>{t("proPresenter.barWaiting")}</span>{/if}
    </span>
    {#if settings.enabled && link.link === "connected" && behind && scene}
      <button onclick={() => rule && app.perform(rule.action)}>{t("proPresenter.startScene", { scene: scene.name })}</button>
    {/if}
    {#if !app.service}<button class="quiet" onclick={() => app.openRemoteSection("propresenter")}>{t("proPresenter.openRules")}</button>{/if}
  </div>
{/if}

<style>
  /* Always one line: the scene buttons below must not move while someone reaches for one. */
  .bar { display: flex; align-items: center; gap: 12px; margin: 0 0 12px; padding: 6px 10px; border: 1px solid var(--line); border-left: 3px solid var(--good); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  .bar.off { border-left-color: var(--line); }
  .bar.failed { border-left-color: var(--bad); }
  label { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .words { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 6px; color: var(--muted); white-space: nowrap; }
  .words > * { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  /* The scene is what matters: a long song title gives way to it. */
  .words > b, .words > small { flex: none; max-width: 60%; }
  .words b { color: var(--text); font-weight: 600; }
  button { flex: none; }
  .failed .words { color: var(--bad); }
  small { color: var(--muted); }
</style>
