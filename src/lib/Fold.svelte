<script lang="ts">
  // A part of a screen that folds to one line, with what matters of it beside its title. Looks like the sections on Remote.
  import type { Snippet } from "svelte";

  let { title, open = $bindable(false), onchoose, beside, children }: {
    title: string;
    open?: boolean;
    /** Somebody opened or closed it, and not the screen by itself. */
    onchoose?: (open: boolean) => void;
    beside?: Snippet;
    children: Snippet;
  } = $props();
</script>

<details bind:open>
  <summary onclick={() => onchoose?.(!open)}><h2>{title}</h2>{@render beside?.()}</summary>
  <div>{@render children()}</div>
</details>

<style>
  details { padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  summary { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 10px; min-height: 32px; cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary::before { content: "▸"; color: var(--muted); width: 12px; display: inline-block; transition: transform 0.15s; }
  details[open] > summary::before { transform: rotate(90deg); }
  summary:hover { background: #ffffff04; border-radius: 4px; }
  h2 { margin: 0; font-size: 16px; }
  div { display: flex; flex-direction: column; gap: 14px; margin-top: 10px; }
</style>
