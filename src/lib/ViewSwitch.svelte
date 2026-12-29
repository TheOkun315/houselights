<script lang="ts">
  // The stage from above or from the front, for Stage and Live alike.
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";

  /** `before`: what has to be finished in the view that is left. */
  let { disabled = false, before }: { disabled?: boolean; before?: () => void } = $props();
</script>

<span class="switch" role="group" aria-label={t("view.title")}>
  {#each ["above", "front"] as const as view (view)}
    <button type="button" {disabled} class={{ on: app.view === view }} aria-pressed={app.view === view} title={t(`view.${view}Hint`)} onclick={() => { before?.(); app.setView(view); }}>{t(`view.${view}`)}</button>
  {/each}
</span>

<style>
  .switch { display: inline-flex; }
  button { border-radius: 0; }
  button:first-child { border-radius: 6px 0 0 6px; }
  button:last-child { border-radius: 0 6px 6px 0; margin-left: -1px; }
</style>
