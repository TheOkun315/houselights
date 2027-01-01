<script lang="ts">
  // LightUsher › Settings… (⌘,): for this Mac, not for the show. Everything here is kept at once.
  import { app } from "./app.svelte";
  import * as api from "./api";
  import { features, IN_SHOWS, uses, type InShow } from "./features.svelte";
  import { chosenPack, packs, t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let mac = $state<api.MacSettings>();
  const read = () => app.attempt(async () => (mac = await api.macSettings()));
  void read();
  const change = (to: Partial<api.MacSettings>) => app.attempt(async () => { mac = await api.setMacSettings(to); });

  function turn(which: InShow, on: boolean) {
    if (which === "presets" && !on) app.editingPreset = null;
    features.set(which, on);
    // Said right here, under the tick: the bar at the top does not ask about it as well.
    if (!on) features.leave(app.show, app.status.file.path);
  }
  const building = $derived(app.status.building);
  const times = $derived(building?.times.length ?? 0);
</script>

<Modal title={t("settings.title")} submit={t("presetEditor.done")} cancel={false} width={560} {onclose} onsubmit={onclose}>
  <p class="muted small">{t("settings.hint")}</p>
  <label class="line"><span>{t("menu.language")}{t("menu.language") === "Language" ? "" : " · Language"}</span>
    <select value={chosenPack()} onchange={(e) => app.attempt(() => api.chooseLanguage(e.currentTarget.value))}>
      {#each packs() as p (p.id)}<option value={p.id}>{p.folder ? t("menu.languageFromFolder", { name: p.name }) : p.name}</option>{/each}
    </select>
  </label>
  {#if mac}
    <label class="line"><span>{t("menu.whenQuitting")}</span>
      <select value={mac.onQuit} onchange={(e) => change({ onQuit: e.currentTarget.value as api.MacSettings["onQuit"] })}>
        <option value="ask">{t("menu.onQuitAsk")}</option>
        <option value="blackout">{t("menu.onQuitBlackout")}</option>
        <option value="leaveOn">{t("menu.onQuitLeaveOn")}</option>
      </select>
    </label>
    {#if mac.atLogin != null}
      <label class="check"><input type="checkbox" checked={mac.atLogin} onchange={async (e) => { const box = e.currentTarget; await change({ atLogin: box.checked }); box.checked = !!mac?.atLogin; }} /> {t("menu.openAtLogin")}</label>
    {/if}
  {/if}
  <h3>{t("settings.features")}</h3>
  <p class="muted small">{t("settings.featuresHint")}</p>
  {#each IN_SHOWS as which (which)}
    <div>
      <label class="check"><input type="checkbox" checked={features.on(which)} onchange={(e) => turn(which, e.currentTarget.checked)} /> <b>{t(`settings.${which}`)}</b></label>
      <p class="muted small under">{t(`settings.${which}Hint`)}</p>
      {#if !features.on(which) && uses(app.show, which)}<p class="small warn under" role="status">{t("features.goesOn")}</p>{/if}
    </div>
  {/each}
  <div>
    <label class="check"><input type="checkbox" checked={features.on("building")} onchange={(e) => features.set("building", e.currentTarget.checked)} /> <b>{t("settings.building")}</b></label>
    <p class="muted small under">{t("settings.buildingHint")}</p>
    {#if !features.on("building") && times}<p class="small warn under" role="status">{t("settings.buildingRuns")}</p>{/if}
  </div>
</Modal>

<style>
  p, h3 { margin: 0; }
  h3 { font-size: 15px; padding-top: 12px; border-top: 1px solid var(--line); }
  .line { display: flex; gap: 12px; align-items: center; justify-content: space-between; }
  .line select { max-width: 300px; }
  .check { display: flex; gap: 8px; align-items: center; }
  .under { margin: 4px 0 0 26px; }
  .warn { color: var(--accent); }
</style>
