<script lang="ts">
  import type { Profile } from "./api";
  import DeviceSearch from "./DeviceSearch.svelte";
  import { t } from "./i18n.svelte";

  let { onpick, onclose, chosen, query, title, help }: { onpick: (profile: Profile) => void; onclose: () => void; chosen?: string; query?: string; title?: string; help?: string } = $props();

  const open = (dialog: HTMLDialogElement) => dialog.showModal();
</script>

<!-- Closing it must not close the dialog it was opened from. -->
<dialog {@attach open} aria-label={title ?? t("devicePicker.title")} onclose={(e) => (e.stopPropagation(), onclose())}>
  <div class="row"><h2 class="grow">{title ?? t("devicePicker.title")}</h2><button type="button" onclick={onclose}>{t("devicePicker.cancel")}</button></div>
  <p class="muted small">{help ?? t("devicePicker.help")}</p>
  <DeviceSearch focus {onpick} {chosen} {query} />
</dialog>

<style>
  dialog { border: 1px solid var(--line); border-radius: 12px; background: var(--panel); color: inherit; padding: 20px; width: 620px; height: 78vh; max-width: 94vw; }
  dialog[open] { display: flex; flex-direction: column; gap: 10px; }
  dialog::backdrop { background: #000a; }
</style>
