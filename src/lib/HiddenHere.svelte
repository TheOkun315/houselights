<script lang="ts">
  // Stands where a tool would, when it is switched off on this Mac and the open show uses it: nobody wonders where it went.
  import { app } from "./app.svelte";
  import { features, uses, type InShow } from "./features.svelte";
  import { t } from "./i18n.svelte";

  let { which }: { which: InShow } = $props();
  const count = $derived(uses(app.show, which));
</script>

{#if !features.on(which) && count}
  <p class="hidden-here"><span>{t("features.mark", { tool: t(`settings.${which}`), count })}</span><button type="button" class="quiet" onclick={() => features.set(which, true)}>{t("building.turnOn")}</button></p>
{/if}

<style>
  .hidden-here { display: flex; align-items: center; gap: 12px; margin: 0; padding: 6px 12px; border: 1px dashed var(--line); border-radius: 8px; color: var(--muted, #aeb5c0); font-size: 13px; }
  span { flex: 1; }
</style>
