<script lang="ts">
  // The padlock in the top bar: while it is closed, everything can be run and nothing can be changed. Against accidents, so
  // without a password: nobody is ever locked out during a service.
  import Modal from "./Modal.svelte";
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";

  const words = $derived(app.locked ? t("lock.unlock") : t("lock.lock"));
</script>

<button class={["lock", { locked: app.locked }]} aria-label={words} title={words} onclick={() => (app.askingLock = true)}>
  <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
    <path d={app.locked ? "M5 7V5a3 3 0 0 1 6 0v2" : "M5 7V4.5a3 3 0 0 1 5.8-1"} fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <rect x="3" y="7" width="10" height="7" rx="1.5" fill="currentColor" />
  </svg>
</button>

{#if app.askingLock}
  <Modal title={words} submit={words} onclose={() => (app.askingLock = false)} onsubmit={() => { app.setLocked(!app.locked); app.askingLock = false; }}>
    <p>{app.locked ? t("lock.unlockExplain") : t("lock.lockExplain")}</p>
  </Modal>
{/if}

<style>
  .lock { flex: none; display: grid; place-items: center; min-height: 30px; padding: 4px 8px; background: none; border-color: transparent; color: var(--muted); }
  .locked { color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, transparent); }
  p { margin: 0; line-height: 1.5; }
</style>
