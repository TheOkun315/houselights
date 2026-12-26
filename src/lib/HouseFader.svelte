<script lang="ts">
  // The house lights' own fader on Live, for the part of a service no scene decides: up for the talk, down for a song.
  // Only when the show has lights ticked as house lights. The engine keeps them from jumping.
  import * as api from "./api";
  import { app, numberOf, percent, stream } from "./app.svelte";
  import { t } from "./i18n.svelte";

  const level = $derived(app.live?.house);
  function set(e: Event) {
    const level = (numberOf(e) ?? 0) / 100;
    stream("house", () => api.perform({ do: "setIntensity", target: "house", level, fade: 0 }));
  }
</script>

{#if level != null}
  <label title={t("live.houseHint")}>
    <span>{t("action.houseLights")}</span>
    <input type="range" aria-label={t("action.houseLights")} min="0" max="100" value={Math.round(level * 100)} style:--fill={percent(level)} oninput={set} />
    <output>{percent(level)}</output>
  </label>
{/if}

<style>
  label { display: flex; align-items: center; gap: 12px; margin: 0 0 12px; color: var(--muted); white-space: nowrap; }
  input { flex: 1; min-width: 0; max-width: 420px; }
  output { width: 38px; font-size: var(--fs-label); font-weight: 600; font-variant-numeric: tabular-nums; color: var(--text); }
</style>
