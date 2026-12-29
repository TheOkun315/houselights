<script lang="ts">
  // Every import into a show that has something in it asks this (Sam, 28 Dec 2026). See merge.ts.
  import type { MergeWay, Merged } from "./merge";
  import { t, tn } from "./i18n.svelte";

  /** `result`: what the merge would do as things are ticked now, for the lines underneath. */
  let { way = $bindable(), result }: { way: MergeWay; result?: Merged } = $props();
  const examples = $derived((result?.renamed ?? []).slice(0, 3).map((r) => r.to).join(", "));
</script>

<fieldset>
  <legend>{t("merge.ask")}</legend>
  <label><input type="radio" name="merge" value="replace" bind:group={way} /><span><b>{t("merge.replace")}</b> {t("merge.replaceIs")}</span></label>
  <label><input type="radio" name="merge" value="both" bind:group={way} /><span><b>{t("merge.both")}</b> {t("merge.bothIs")}</span></label>
  {#if result}
    <div class="muted small" aria-live="polite">
      {#if result.renamed.length}<p>{tn("merge.renamed", result.renamed.length, { examples })}</p>{/if}
      {#if result.unpatched.length}<p class="warn">{tn("merge.unpatched", result.unpatched.length, { names: result.unpatched.slice(0, 6).join(", ") })}</p>{/if}
      {#if result.notesKept.length}<p>{t("merge.notesKept", { notes: result.notesKept.join(", ") })}</p>{/if}
    </div>
  {/if}
</fieldset>

<style>
  fieldset { display: grid; gap: 8px; min-width: 0; margin: 4px 0 12px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; }
  legend { padding: 0 6px; font-weight: 600; }
  label { display: flex; gap: 10px; align-items: flex-start; line-height: 1.35; }
  input { flex: none; width: 14px; height: 14px; margin: 2px 0 0; }
  p { margin: 2px 0 0; }
  .warn { color: var(--accent); }
</style>
