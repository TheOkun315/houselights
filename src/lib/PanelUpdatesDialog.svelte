<script lang="ts">
  // What is happening to the panels being updated. It only shows it (panelUpdates does the work), so it can be closed at
  // any time: from any screen, "Updating panels" in the top bar opens it again.
  import Modal from "./Modal.svelte";
  import { kindOf, panelUpdates as updates } from "./panelUpdates.svelte";
  import { message, t, tn } from "./i18n.svelte";
</script>

<Modal title={t("remote.reviewTitle")} width={660} onclose={() => updates.close()}
  onsubmit={() => (updates.started ? updates.close() : updates.start())}
  submit={updates.started ? (updates.active ? t("remote.keepUpdating") : t("remote.close")) : tn("remote.updatePanels", updates.selected.length)}
  cancel={updates.started ? false : t("remote.cancel")} disabled={!updates.started && !updates.selected.length}>
  <p class="warn">{t("remote.eachPanelOff")}</p>
  <p class="muted small">{t("remote.usbFirst")}</p>
  {#if updates.started}
    <div class="row">
      <b role="status">{t("remote.updatesBack", { done: updates.done, all: updates.selected.length })}</b>
      {#if updates.waiting}<button type="button" class="quiet" onclick={() => updates.leaveRest()}>{t("remote.leaveRest", { count: updates.waiting })}</button>{/if}
    </div>
  {/if}
  <ul>
    {#each updates.rows as row (row.panel.key)}
      <li>
        <label class="row">
          <input type="checkbox" bind:checked={row.selected} disabled={updates.started} />
          <span class="identity">
            <b>{row.panel.name || row.panel.kind}</b>
            <span class="muted small">{kindOf(row.panel.board) ?? row.panel.kind} · {row.panel.device ? "USB" : "Wi-Fi"} · {row.panel.version} → {updates.version}</span>
            <span class="muted small">{row.panel.id || row.panel.device || row.panel.address}</span>
          </span>
        </label>
        <div class={["result", { failed: row.state === "failed" || row.state === "late", listening: row.state === "back" }]} role="status">
          {#if !row.selected}{t("remote.notSelected")}
          {:else if row.state === "waiting"}{t("remote.waiting")}
          {:else if row.state === "updating"}{t("remote.updating")}
          {:else if row.state === "sent"}{t("remote.sentWaiting")}
          {:else if row.state === "back"}{t("remote.backOnVersion", { version: updates.version })}
          {:else if row.state === "late"}{t("remote.notBackYet")}
          {:else}{t("remote.failedReason", { reason: row.reason })}{/if}
        </div>
        {#if row.selected && (row.state === "failed" || row.state === "late")}
          <button type="button" class="quiet retry" disabled={updates.installingOn(row.panel.device)}
            aria-label={t("remote.tryAgainFor", { name: row.panel.name || message(row.panel.kind) })} onclick={() => updates.retry(row)}>{t("remote.tryAgain")}</button>
        {/if}
      </li>
    {/each}
  </ul>
</Modal>

<style>
  p { margin: 0; }
  .warn { color: #ffb84d; }
  ul { display: grid; gap: 10px; list-style: none; padding: 0; margin: 0; }
  li { border: 1px solid var(--line); border-radius: 8px; padding: 12px; }
  label { align-items: flex-start; }
  .identity { display: grid; gap: 4px; min-width: 0; overflow-wrap: anywhere; }
  .result { margin-top: 8px; }
  .failed { color: #ff8a80; }
  .listening { color: var(--good); }
  .retry { margin-top: 6px; }
</style>
