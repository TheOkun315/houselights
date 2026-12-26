<script lang="ts">
  // The check that ran by itself before a service found something: on every tab, until it is put right or dismissed.
  import { untrack } from "svelte";
  import { app } from "./app.svelte";
  import { moment } from "./clock";
  import { t, tn } from "./i18n.svelte";
  import ReadyDialog from "./ReadyDialog.svelte";
  import { ready } from "./ready.svelte";

  $effect(() => {
    void app.status;
    untrack(() => ready.tick());
  });
  const bad = $derived(ready.bad);
</script>

{#if bad.length && ready.found}
  <div class="ready" role="alert">
    <span class="muted">{moment(ready.found.at / 1000)}</span>
    <b>{tn("ready.notice", bad.length)}</b>
    <span class="first">{bad[0].text}</span>
    <button class="primary" onclick={() => (ready.open = true)}>{t("ready.look")}</button>
    <button onclick={() => ready.dismiss()}>{t("patch.dismiss")}</button>
  </div>
{/if}
{#if ready.open}<ReadyDialog onclose={() => (ready.open = false)} />{/if}

<style>
  /* Over the bottom edge, not in the page: no scene button, nor GO just above it, may move as somebody reaches for it. */
  .ready { position: fixed; inset: auto 0 0; z-index: 30; box-shadow: 0 -10px 24px #000a; display: flex; align-items: center; gap: 12px; padding: 8px 14px; border-left: 6px solid var(--accent); border-top: 1px solid var(--line); background: var(--raised); }
  .ready b, .ready button { flex: none; }
  .first { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
