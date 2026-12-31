<script lang="ts">
  // Command-F on Live: type a part of a name, Return starts the one that is marked. The stage and the buttons stay in sight behind it.
  import { app } from "./app.svelte";
  import { features } from "./features.svelte";
  import { find, type Found } from "./find";
  import { t } from "./i18n.svelte";

  let { strips, onclose }: { strips: Map<string, { color: string; share: number }[]>; onclose: () => void } = $props();

  let text = $state("");
  let at = $state(0);
  const found = $derived(find({ ...app.show, macros: app.show.macros.filter((m) => features.on(m.song ? "songs" : "macros")) }, text));
  const on = (f: Found) => (f.kind === "scene" ? !!app.live?.scenes.includes(f.scene!) : f.kind === "cue" && app.live?.cue === f.key.slice(4));

  function start(f: Found | undefined) {
    if (!f) return;
    app.perform(f.action);
    onclose();
  }
  function keydown(e: KeyboardEvent) {
    // Return also ends a word that is being composed, in Korean or Chinese.
    if (e.isComposing) return;
    if (e.key === "Enter") {
      e.preventDefault();
      if (!e.repeat) start(found[at]);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      at = Math.max(0, Math.min(found.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)));
    }
  }
</script>

<dialog {@attach (dialog: HTMLDialogElement) => dialog.showModal()} aria-label={t("find.title")} {onclose} onclick={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="box">
    <!-- svelte-ignore a11y_autofocus (it was opened to type in) -->
    <input type="text" autofocus autocomplete="off" spellcheck="false" role="combobox" aria-expanded={!!found.length} aria-controls="found" aria-activedescendant={found[at] ? `found-${at}` : undefined}
      aria-label={t("find.title")} placeholder={t("find.placeholder")} bind:value={text} oninput={() => (at = 0)} onkeydown={keydown} />
    <div id="found" role="listbox" aria-label={t("find.title")}>
      {#each found as f, i (f.key)}
        <button type="button" id="found-{i}" role="option" tabindex="-1" aria-selected={i === at} class={{ at: i === at }} onclick={() => start(f)}>
          <span class="name"><b>{f.name}</b><small>{t(`action.${f.kind}`)}{f.more && ` ${f.more}`}{on(f) ? ` · ${t("live.on")}` : ""}</small></span>
          <span class="strip" aria-hidden="true">{#each (f.scene && strips.get(f.scene)) || [] as c (c.color)}<i style:background={c.color} style:flex-grow={c.share}></i>{/each}</span>
        </button>
      {/each}
    </div>
    <p class="muted small" role="status">{text.trim() && !found.length ? t("find.none") : t("find.hint")}</p>
  </div>
</dialog>

<style>
  dialog { width: 460px; max-width: 94vw; margin: 90px auto auto; padding: 0; border: 1px solid var(--accent); border-radius: 12px; background: var(--panel); color: inherit; box-shadow: 0 20px 70px #000c; }
  dialog::backdrop { background: transparent; }
  .box { display: grid; gap: 8px; padding: 12px; }
  input { width: 100%; font-size: 17px; }
  #found { display: grid; gap: 4px; }
  #found button { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border: 1px solid transparent; background: none; text-align: left; }
  #found button:hover { background: var(--raised); }
  #found button.at { border-color: var(--accent); background: var(--raised); }
  .name { flex: 1; min-width: 0; }
  .name b, .name small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name small { color: var(--muted); }
  .strip { display: flex; width: 90px; height: 6px; border-radius: 3px; overflow: hidden; }
  p { margin: 0; }
</style>
