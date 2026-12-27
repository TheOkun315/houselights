<script lang="ts">
  // Before the service view: which scenes and macros get a button there. And the question before leaving it, so that nobody
  // lands among the settings by a stray click.
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";

  const leaving = app.service;
  const close = () => (app.askingService = false);
  /** The ids without a button. */
  let hidden = $state(app.show.serviceHidden ?? []);
  const lists = $derived([
    { name: t("live.scenes"), items: app.show.scenes },
    { name: t("live.macros"), items: app.show.macros },
  ].filter((list) => list.items.length));
  const all = $derived(lists.flatMap((list) => list.items.map((item) => item.id)));
  const toggle = (id: string) => (hidden = hidden.includes(id) ? hidden.filter((x) => x !== id) : [...hidden, id]);

  let busy = $state(false);
  async function open() {
    const now = all.filter((id) => hidden.includes(id));
    if (!app.locked && now.join() !== (app.show.serviceHidden ?? []).join()) {
      busy = true;
      const saved = await app.edit((s) => (s.serviceHidden = now));
      busy = false;
      // Why not is in the bar at the top.
      if (!saved) return close();
    }
    app.setService(true);
    close();
  }
</script>

{#if leaving}
  <Modal title={t("service.leave")} submit={t("service.leave")} onclose={close} onsubmit={() => { app.setService(false); close(); }}>
    <p>{t("service.leaveExplain")}</p>
  </Modal>
{:else}
  <Modal title={t("service.title")} width={520} submit={t("service.open")} {busy} disabled={busy} onclose={close} onsubmit={open}>
    <!-- Empty: the last button then has the focus from the start, and not None. -->
    {#snippet choices()}{/snippet}
    <p>{t("service.explain")}</p>
    {#if all.length}
      <div class="row">
        <b class="grow">{t("service.choose")}</b>
        <button type="button" class="quiet" disabled={app.locked || !all.some((id) => hidden.includes(id))} onclick={() => (hidden = [])}>{t("service.all")}</button>
        <button type="button" class="quiet" disabled={app.locked || all.every((id) => hidden.includes(id))} onclick={() => (hidden = [...all])}>{t("service.none")}</button>
      </div>
      {#if app.locked}<p class="muted small">{t("lock.banner")}</p>{/if}
      {#each lists as list (list.name)}
        <fieldset disabled={app.locked}>
          <legend>{list.name}</legend>
          <div class="ticks">
            {#each list.items as item (item.id)}
              <label><input type="checkbox" checked={!hidden.includes(item.id)} onchange={() => toggle(item.id)} /><i style:background={item.color}></i><span>{item.name}</span></label>
            {/each}
          </div>
        </fieldset>
      {/each}
    {/if}
  </Modal>
{/if}

<style>
  p { margin: 0; line-height: 1.5; }
  fieldset { min-width: 0; margin: 0; padding: 0; border: 0; }
  legend { padding: 0 0 6px; color: var(--muted); font-size: var(--fs-small); }
  .ticks { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 2px 14px; }
  label { display: flex; align-items: center; gap: 8px; min-width: 0; min-height: 28px; }
  label i { flex: none; width: 12px; height: 12px; border-radius: 3px; }
  label span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
