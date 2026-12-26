<script lang="ts">
  // Live > Cues from ProPresenter…: the playlist as it stands there, a scene for each row, and the ticked ones become the
  // cue list. Nothing changes until the button is pressed, and Undo brings the old list back.
  import * as api from "./api";
  import { app, newId } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { t, tn } from "./i18n.svelte";
  import { fromPlaylist, offers, type Offer } from "./playlistCues";

  let { onclose }: { onclose: () => void } = $props();

  let playlist = $state("");
  let rows = $state<Offer[] | null>(null);
  let replace = $state(true);
  /** As it was last time: rules that go to cues mean ProPresenter starts them. */
  let follow = $state(app.show.proPresenter.rules.some((r) => r.action.do === "goToCue"));
  $effect(() => {
    void app.attempt(api.proPresenterNames).then((names) => {
      playlist = names?.playlist ?? "";
      rows = offers(app.show, names?.order ?? []);
    });
  });
  const count = $derived(rows?.filter((r) => r.use && r.scene).length ?? 0);

  async function make() {
    const { cues, rules } = fromPlaylist(app.show, $state.snapshot(rows ?? []), { replace, follow }, newId);
    await app.edit((s) => {
      s.cues = cues;
      s.proPresenter.rules = rules;
    });
    onclose();
  }
</script>

<Modal title={t("playlistCues.title")} width={640} submit={tn("playlistCues.submit", count)} disabled={!count} {onclose} onsubmit={make}>
  {#if rows?.length}
    <p class="muted small">{t("playlistCues.intro", { playlist })}</p>
    <div class="rows">
      {#each rows as row, i (i)}
        <div class={["line", { header: row.header, off: !row.use }]}>
          <label><input type="checkbox" checked={row.use} disabled={!row.scene} onchange={(e) => (row.use = e.currentTarget.checked)} /> <span>{row.name}</span></label>
          <select aria-label={t("playlistCues.sceneFor", { name: row.name })} value={row.scene} onchange={(e) => { row.scene = e.currentTarget.value; row.use = !!row.scene; }}>
            <option value="">{t("playlistCues.noScene")}</option>
            {#each app.show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
        </div>
      {/each}
    </div>
    <label class="follow"><input type="checkbox" bind:checked={follow} />
      <span>{t("playlistCues.follow")}<small class="muted">{t("playlistCues.followHint")}</small></span></label>
    {#if app.show.cues.length}
      <label class="row">{t("playlistCues.oldList")}
        <select value={replace ? "replace" : "add"} onchange={(e) => (replace = e.currentTarget.value === "replace")}>
          <option value="replace">{t("playlistCues.replace")}</option>
          <option value="add">{t("playlistCues.add")}</option>
        </select></label>
      {#if replace}<p class="muted small">{t("playlistCues.kept")}</p>{/if}
    {/if}
  {:else if rows}
    <p>{t("playlistCues.none")}</p>
  {/if}
</Modal>

<style>
  .rows { display: grid; gap: 4px; }
  .follow { display: flex; gap: 10px; align-items: flex-start; }
  .follow input { margin-top: 2px; flex: none; }
  .follow span, .follow small { display: grid; gap: 2px; }
  .line { display: grid; grid-template-columns: minmax(0, 1fr) 220px; gap: 12px; align-items: center; padding-left: 20px; }
  .line.header { padding-left: 0; font-weight: 600; }
  .line label { display: flex; gap: 10px; align-items: center; min-width: 0; }
  .line label span { overflow-wrap: anywhere; }
  .line.off label span { color: var(--muted); }
</style>
