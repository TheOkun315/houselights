<script lang="ts">
  import { PALETTE } from "./app.svelte";
  import { t } from "./i18n.svelte";
  let { color = $bindable() }: { color: string } = $props();
</script>

<div class="row" role="radiogroup" aria-label={t("swatches.label")}>
  {#each PALETTE as choice (choice)}
    <button
      type="button"
      role="radio"
      aria-checked={color === choice}
      aria-label={choice}
      class={{ chosen: color === choice }}
      style:background={choice}
      onclick={() => (color = choice)}
    ></button>
  {/each}
</div>

<style>
  button { width: 26px; min-height: 26px; padding: 0; border-radius: 50%; border: 2px solid transparent; }
  .chosen { border-color: #fff; }
</style>
