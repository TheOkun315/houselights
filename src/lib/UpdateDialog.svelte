<script lang="ts">
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { panelUpdates } from "./panelUpdates.svelte";
  import Modal from "./Modal.svelte";
  import { message, t } from "./i18n.svelte";

  let installing = $state(false);
  let failed = $state("");
  /** The changelog's own words, without its markdown stars, and with its wrapped lines joined again. */
  const notes = $derived((app.update?.notes ?? "").replace(/\*\*/g, "").replace(/\n[ \t]+(?=\S)/g, " "));

  async function install() {
    installing = true;
    failed = "";
    try {
      await api.installUpdate(); // HouseLights restarts when this succeeds
    } catch (e) {
      failed = String(e);
      installing = false;
    }
  }
</script>

{#if app.updateAnswer && !app.update}
  <Modal title={t("update.checkTitle")} submit={t("update.ok")} cancel={false} onsubmit={() => ((app.showUpdate = false), (app.updateAnswer = ""))} onclose={() => ((app.showUpdate = false), (app.updateAnswer = ""))}>
    <p class="answer">{message(app.updateAnswer)}</p>
  </Modal>
{:else if app.update}
  <Modal
    title={t("update.ready", { version: app.update.version })}
    submit={installing ? t("update.installing") : t("update.installNow")}
    cancel={installing ? false : t("update.later")}
    disabled={installing || panelUpdates.active}
    busy={installing}
    width={560}
    onsubmit={install}
    onclose={() => (app.showUpdate = false)}
  >
    <p class="warn">{t(panelUpdates.active ? "update.panelsFirst" : "update.warn")}</p>
    {#if notes}<div class="notes">{notes}</div>{/if}
    {#if failed}<p class="bad">{message(failed)}</p>{/if}
  </Modal>
{/if}

<style>
  .answer { margin: 0; }
  .warn { margin: 0; color: var(--accent); }
  .notes { white-space: pre-wrap; max-height: 46vh; overflow: auto; padding: 12px; border-radius: 8px; background: #111317;
           border: 1px solid var(--line); color: var(--muted); font-size: 13px; line-height: 1.5; }
  .bad { margin: 0; color: #ff8a80; }
</style>
