<script lang="ts">
  import * as api from "../api";
  import { ROLES, type Profile } from "../api";
  import { app, newId } from "../app.svelte";
  import { deviceDraft } from "../deviceDraft.svelte";
  import DeviceSearch from "../DeviceSearch.svelte";
  import { locale, t, tn } from "../i18n.svelte";

  let draft = $derived(deviceDraft.draft);
  let chosen = $derived(deviceDraft.chosen);
  let updating = $state(false);
  const own = $derived(app.show.profiles.some((p) => p.id === draft?.id));
  const used = $derived(app.show.fixtures.filter((f) => f.profile === chosen).length);
  const locked = $derived(app.generic.some((p) => p.id === draft?.id));
  const hasRowErrors = $derived(draft?.channels.some((_, i) => rowErrors(i).length > 0) ?? false);

  function rowErrors(i: number): string[] {
    if (!draft) return [];
    const channel = draft.channels[i];
    const name = channel.name.trim().toLocaleLowerCase();
    const errors: string[] = [];
    if (!name) errors.push("devices.errName");
    else if (draft.channels.some((other, j) => j !== i && other.name.trim().toLocaleLowerCase() === name))
      errors.push("devices.errTwice");
    if (channel.fineOf && !draft.channels.some((other) => other !== channel && other.name === channel.fineOf && !other.fineOf))
      errors.push("devices.errCoarse");
    return errors;
  }

  async function leaveUnsaved() {
    return !deviceDraft.dirty || (await api.leaveDevice(draft?.name ?? t("devices.thisDevice")));
  }

  async function open(p: Profile) {
    if (chosen === p.id && draft) return;
    if (!(await leaveUnsaved())) return;
    deviceDraft.set($state.snapshot(p) as Profile, p.id);
  }

  async function create(from?: Profile) {
    if (!(await leaveUnsaved())) return;
    const copy: Profile = from
      ? { ...$state.snapshot(from), name: t("devices.copyName", { name: from.name }) }
      : { id: "", manufacturer: t("devices.custom"), name: t("devices.newDeviceName"), channels: [{ name: t("devices.dimmerChannel"), role: "dimmer", default: 0 }] };
    copy.id = newId(copy.name);
    deviceDraft.set(copy, undefined, false);
  }

  async function save() {
    if (hasRowErrors) return;
    const result = $state.snapshot(draft!);
    const done = await app.edit((s) => {
      const index = s.profiles.findIndex((p) => p.id === result.id);
      if (index < 0) s.profiles.push(result);
      else s.profiles[index] = result;
    });
    if (done) {
      deviceDraft.chosen = result.id;
      deviceDraft.markSaved(result);
    }
  }

  async function remove() {
    if (await app.edit((s) => (s.profiles = s.profiles.filter((p) => p.id !== chosen)))) deviceDraft.clear();
  }

  async function update() {
    updating = true;
    const library = await app.attempt(api.updateLibrary);
    if (library) app.library = library;
    updating = false;
  }

  function addChannel() {
    const names = draft!.channels.map((c) => c.name);
    let n = names.length + 1;
    while (names.includes(t("devices.channelN", { n }))) n++;
    draft!.channels.push({ name: t("devices.channelN", { n }), role: "other", default: 0 });
  }

  function rename(i: number, name: string) {
    const before = draft!.channels[i].name;
    for (const c of draft!.channels) if (c.fineOf === before) c.fineOf = name;
    draft!.channels[i].name = name;
  }
</script>

<div class="layout">
  <section class="panel">
    <div class="row">
      <button onclick={() => create()}>{t("devices.newDevice")}</button>
      <button title={t("devices.importTitle")} onclick={() => app.load(api.importFixtures)}>{t("devices.importFile")}</button>
    </div>
    <DeviceSearch {chosen} onpick={open} />
    {#if app.library}
      <p class="muted small row"><span class="grow">{t("devices.libraryOf", { date: new Date(`${app.library.date}T12:00`).toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" }) })}</span>
        <button class="quiet" disabled={updating} onclick={update}>{updating ? t("devices.checking") : t("devices.checkNow")}</button></p>
    {/if}
  </section>

  <section class="panel editor">
    {#if draft}
      <div class="editor-heading">
        <div class="row">
          <label class="field"><span>{t("devices.maker")}</span><input bind:value={draft.manufacturer} disabled={locked} /></label>
          <label class="field grow"><span>{t("devices.name")}</span><input bind:value={draft.name} disabled={locked} /></label>
        </div>
        <div class="row summary small">
          <span>{tn("devices.channels", draft.channels.length)}</span>
          <span>{used ? tn("devices.usedBy", used) : t("devices.notUsed")}</span>
          <span>{locked ? t("devices.builtInType") : own || !chosen ? t("devices.showsOwn") : t("devices.libraryType")}</span>
          {#if deviceDraft.dirty}<span class="unsaved">{t("devices.unsaved")}</span>{/if}
          <span class="grow"></span>
          {#if locked}<button onclick={() => create(draft)}>{t("devices.makeCopy")}</button>
          {:else}<button class="primary" disabled={hasRowErrors} onclick={save}>{own || !chosen ? t("devices.save") : t("devices.addToShow")}</button>{/if}
        </div>
      </div>
      <div class="scroll">
        <table>
          <thead>
            <tr><th>#</th><th>{t("devices.channel")}</th><th>{t("devices.whatItDoes")}</th><th>{t("devices.valueWhenIdle")}</th><th>{t("devices.finePartOf")}</th><th></th></tr>
            <tr class="table-help"><th colspan="6">{t("devices.idleHelp")}</th></tr>
          </thead>
          <tbody>
            {#each draft.channels as c, i (c)}
              <tr>
                <td class="muted">{i + 1}</td>
                <td><input aria-label={t("devices.channelName")} value={c.name} disabled={locked} onchange={(e) => { e.currentTarget.value = e.currentTarget.value.trim(); rename(i, e.currentTarget.value); }} />
                  {#each rowErrors(i).filter((error) => error !== "devices.errCoarse") as error}<span class="row-error">{t(error)}</span>{/each}</td>
                <td><select aria-label={t("devices.role")} bind:value={c.role} disabled={locked}>{#each ROLES as role (role)}<option value={role}>{t(`roles.${role}`)}</option>{/each}</select></td>
                <td><input aria-label={t("devices.valueWhenIdle")} type="number" min="0" max="255" bind:value={c.default} disabled={locked} /></td>
                <td>
                  <select aria-label={t("devices.finePartOf")} value={c.fineOf ?? ""} disabled={locked} onchange={(e) => (c.fineOf = e.currentTarget.value || undefined)}>
                    <option value="">–</option>
                    {#each draft.channels.filter((o) => o !== c && !o.fineOf) as o (o)}<option value={o.name}>{o.name}</option>{/each}
                  </select>
                  {#if c.fineOf && !draft.channels.some((o) => o !== c && o.name === c.fineOf && !o.fineOf)}<span class="row-error">{t("devices.errCoarse")}</span>{/if}
                </td>
                <td>{#if !locked}<button class="quiet delete" disabled={draft.channels.length === 1} onclick={() => draft!.channels.splice(i, 1)}>{t("devices.delete")}</button>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <div class="row">
        {#if locked}
          <span class="muted">{t("devices.builtInLocked")}</span>
        {:else}
          <button onclick={addChannel}>{t("devices.addChannel")}</button>
          <span class="grow"></span>
          {#if own}<button class="delete" disabled={used > 0} title={used ? tn("devices.usedBy", used) : undefined} onclick={remove}>{t("devices.deleteType")}</button>{/if}
        {/if}
      </div>
    {:else}
      <div class="device-empty">
        <svg aria-hidden="true" width="144" height="104" viewBox="0 0 144 104" fill="none">
          <rect x="12" y="12" width="120" height="80" rx="12" fill="#172334" stroke="#45536a" />
          <path d="M36 30v44M60 30v44M84 30v44M108 30v44" stroke="#637086" stroke-width="3" stroke-linecap="round" />
          <g fill="#ffb84d" stroke="#172334" stroke-width="2"><rect x="29" y="40" width="14" height="12" rx="3"/><rect x="53" y="58" width="14" height="12" rx="3"/><rect x="77" y="33" width="14" height="12" rx="3"/><rect x="101" y="49" width="14" height="12" rx="3"/></g>
        </svg>
        <h2>{t("devices.deviceChannels")}</h2>
        <p class="empty">{t("devices.emptyHelp")}</p>
      </div>
    {/if}
  </section>
</div>

<style>
  .layout { display: grid; grid-template-columns: 320px 1fr; gap: var(--sp-5); min-height: 0; }
  section { display: flex; flex-direction: column; gap: 12px; }
  .editor { min-height: 0; }
  .editor-heading { position: sticky; top: 0; z-index: 2; display: flex; flex-direction: column; gap: 10px; background: #1b1e24; padding-bottom: 8px; }
  .summary { align-items: center; flex-wrap: wrap; gap: 8px 16px; color: #aeb5c0; }
  .unsaved { color: #ffb84d; }
  .scroll { min-height: 0; overflow: auto; }
  .table-help th { font-size: 12px; font-weight: 400; text-align: left; color: #aeb5c0; white-space: normal; }
  .row-error { display: block; color: #ffb84d; font-size: 12px; margin-top: 4px; }
  td input, td select { width: 100%; }
  td input[type="number"] { width: 80px; }
  .device-empty { margin: auto; padding: 32px 20px; max-width: 460px; display: grid; justify-items: center; gap: 16px; text-align: center; }
  .device-empty h2 { font-size: 18px; }
  .device-empty .empty { padding: 0; font-size: 14px; line-height: 1.7; }
</style>
