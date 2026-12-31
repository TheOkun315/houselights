<script lang="ts">
  // In the import dialogs: what comes in uses tools that are switched off on this Mac. Ticked, they are turned on with it; else they come in hidden.
  import { features, type InShow } from "./features.svelte";
  import { t } from "./i18n.svelte";

  /** `show`: the parts that are ticked. `off`: bound, what somebody unticked. */
  let { show, off = $bindable([]) }: { show: Parameters<typeof features.hidden>[0]; off?: InShow[] } = $props();
  const hidden = $derived(features.hidden(show));
</script>

{#if hidden.length}
  <div class="uses" role="group" aria-label={t("features.import")}>
    <b>{t("features.import")}</b>
    {#each hidden as which (which)}
      <label><input type="checkbox" checked={!off.includes(which)} onchange={(e) => (off = e.currentTarget.checked ? off.filter((o) => o !== which) : [...off, which])} />
        <span>{t(`settings.${which}`)}</span></label>
    {/each}
    <small class="muted">{t("features.importLeft")}</small>
  </div>
{/if}

<style>
  .uses { display: grid; gap: 6px; padding: 10px 12px; border: 1px solid var(--accent); border-radius: 8px; }
  label { display: flex; gap: 8px; align-items: center; }
</style>
