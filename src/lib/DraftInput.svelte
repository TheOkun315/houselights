<script lang="ts">
  // A text or number field for one thing in the show (a light, a stage object) that the screen
  // can swap for another while it has the keyboard. Clicking another light picks it before the
  // field reports its change, so this field keeps what was typed, and for which thing, and saves
  // it when Enter is pressed, when the thing changes, or when the field goes away.
  import { untrack } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";

  let { owner, value, save, ...rest }: Omit<HTMLInputAttributes, "value"> & {
    /** Id of the thing being edited. */
    owner: string;
    value: string | number | null | undefined;
    save: (owner: string, text: string) => void;
  } = $props();

  let field = $state<HTMLInputElement>();
  let draft = $state({ owner: "", text: "", saved: "" });

  $effect.pre(() => {
    const next = { owner, text: String(value ?? "") };
    untrack(() => {
      if (draft.owner !== next.owner) {
        flush();
        draft = { ...next, saved: next.text };
      } else if (document.activeElement !== field) {
        // Changed elsewhere, by another screen or Undo.
        draft = { ...next, saved: next.text };
      }
    });
  });
  $effect(() => () => untrack(flush));

  function flush() {
    if (!draft.owner || draft.text === draft.saved) return;
    draft.saved = draft.text;
    save(draft.owner, draft.text);
  }
</script>

<input bind:this={field} {...rest} value={draft.text} oninput={(e) => (draft.text = e.currentTarget.value)} onchange={flush} />
