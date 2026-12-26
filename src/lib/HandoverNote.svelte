<script lang="ts">
  // Live: a note one volunteer left for the next, at the top until somebody ticks it off. File > Note for the Next
  // Volunteer… writes it.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { locale, t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";

  const note = $derived(app.status.handover);
  /** With the date: a note may be weeks old. */
  const when = (at: number) => new Date(at * 1000).toLocaleDateString(locale(), { weekday: "long", month: "long", day: "numeric" });
  let text = $state("");
  $effect(() => {
    if (app.noting) text = app.status.handover?.text ?? "";
  });
  async function save() {
    if ((await app.attempt(async () => (await api.leaveNote(text), true))) === true) app.noting = false;
  }
</script>

{#if note}
  <div class="note" role="note">
    <p><small>{t("handover.from", { when: when(note.at) })}</small>{note.text}</p>
    <button class="quiet" onclick={() => (app.noting = true)}>{t("handover.change")}</button>
    <button title={t("handover.doneHint")} onclick={() => app.attempt(() => api.leaveNote(""))}>{t("handover.done")}</button>
  </div>
{/if}
{#if app.noting}
  <Modal title={t("handover.title")} width={520} disabled={!text.trim() && !note} onclose={() => (app.noting = false)} onsubmit={save}>
    <p class="muted small">{t("handover.intro")}</p>
    <!-- svelte-ignore a11y_autofocus (the only thing to do here) -->
    <textarea rows="5" maxlength="600" autofocus aria-label={t("handover.title")} placeholder={t("handover.example")} bind:value={text}></textarea>
  </Modal>
{/if}

<style>
  .note { display: flex; align-items: flex-start; gap: 10px; margin: 0 0 12px; padding: 10px 12px; border: 1px solid var(--accent); border-left-width: 6px; border-radius: 8px; background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .note p { flex: 1; min-width: 0; max-height: 7.5em; margin: 0; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; }
  .note small { display: block; color: var(--muted); }
  .note button { flex: none; }
  textarea { width: 100%; resize: vertical; font: inherit; }
</style>
