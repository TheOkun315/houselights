<script lang="ts">
  // From a phone (somebody in the nursery or at the door) to whoever sits at the Mac: on every tab, until it is read.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { locale, t } from "./i18n.svelte";

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });
</script>

<div class="place"><div class="here" role="alert">
  {#each app.status.here ?? [] as m (m.number)}
    <p><span class="from">✉︎ {t("messages.fromPhone", { time: time(m.sent) })}</span><b>{m.text}</b>
      <button onclick={() => app.attempt(() => api.messageSeenHere(m.number, true))}>{t("messages.comingHere")}</button>
      <button class="primary" onclick={() => app.attempt(() => api.messageSeenHere(m.number, false))}>{t("messages.seenHere")}</button></p>
  {/each}
</div></div>

<style>
  /* Over the page, not in it: a scene button must not move as somebody reaches for it. Two at a time, then it scrolls. */
  .place { position: relative; z-index: 30; }
  .here { position: absolute; inset: 0 0 auto; max-height: 100px; overflow-y: auto; box-shadow: 0 10px 24px #000a; }
  p { display: flex; align-items: center; gap: 12px; margin: 0; padding: 8px 14px; border-left: 6px solid var(--accent); border-bottom: 1px solid var(--line); background: var(--raised); }
  button { flex: none; }
  .from { color: var(--muted); white-space: nowrap; }
  b { flex: 1; min-width: 0; font-size: 16px; overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
</style>
