<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { t } from "./i18n.svelte";

  let { title, onclose, onsubmit, submit = t("modal.save"), cancel = t("modal.cancel"), disabled = false, busy = false, width = 420, choices, children }: {
    title: string;
    /** Text of the button that closes without saving. False for none. */
    cancel?: string | false;
    onclose: () => void;
    onsubmit: () => void;
    submit?: string;
    disabled?: boolean;
    /** Saving: Escape and Cancel cannot close it, so an error and Try again stay where they can be seen. */
    busy?: boolean;
    width?: number;
    /** More buttons, before the last one. The last one then has the focus from the start. */
    choices?: Snippet;
    children: Snippet;
  } = $props();

  const open = (dialog: HTMLDialogElement) => {
    const from = document.activeElement;
    dialog.showModal();
    if (choices) dialog.querySelector<HTMLElement>("button.primary")?.focus();
    // Taken away without close(), a dialog does not give the focus back by itself. Not when another one has it by now.
    return () => setTimeout(() => { if (from instanceof HTMLElement && from.isConnected && document.activeElement === document.body) from.focus(); });
  };

  /** Escape closed it. Whoever opened it may keep it, to show something else in it. */
  async function closed(dialog: HTMLDialogElement) {
    if (!busy) onclose();
    await tick();
    if (dialog.isConnected && !dialog.open) open(dialog);
  }
</script>

<dialog {@attach open} aria-label={title} style:width="{width}px"
  oncancel={(e) => { if (busy) e.preventDefault(); }}
  onclose={(e) => closed(e.currentTarget as HTMLDialogElement)}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      onsubmit();
    }}
  >
    <h2>{title}</h2>
    <div class="body">{@render children()}</div>
    <div class="row end">
      {#if cancel}<button type="button" disabled={busy} onclick={onclose}>{cancel}</button>{/if}
      {@render choices?.()}
      <button class="primary" {disabled}>{submit}</button>
    </div>
  </form>
</dialog>

<style>
  dialog { border: 1px solid var(--line); border-radius: 12px; background: var(--panel); color: inherit; padding: 20px; max-height: 88vh; max-width: 94vw; }
  dialog::backdrop { background: #000a; }
  form, .body { display: grid; gap: 16px; }
  .end { justify-content: flex-end; }
  dialog { overflow: hidden; box-shadow: 0 20px 70px #0009; }
  form { max-height: calc(88vh - 42px); grid-template-rows: auto minmax(0, 1fr) auto; }
  .body { overflow-y: auto; min-height: 0; padding: 3px; margin: -3px; }
  .end { border-top: 1px solid var(--line); padding-top: 12px; }
</style>
