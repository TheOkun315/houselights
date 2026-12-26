<script lang="ts">
  // File > Earlier Versions…: the copies HouseLights put aside, with what is different now, and going back to one.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import { difference } from "./changes";
  import { locale, t, tn } from "./i18n.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let versions = $state<api.Version[] | null>(null);
  let chosen = $state("");
  let busy = $state(false);
  $effect(() => {
    void app.attempt(api.earlierVersions).then((found) => (versions = found ?? []));
  });
  const version = $derived(versions?.find((v) => v.file === chosen));

  const when = (at: number) => {
    const date = new Date(at);
    const thisYear = date.getFullYear() === new Date().getFullYear();
    return date.toLocaleString(locale(), { weekday: "long", month: "long", day: "numeric", ...(thisYear ? {} : { year: "numeric" }), hour: "numeric", minute: "2-digit" });
  };

  async function goBack() {
    if (!version) return;
    // Another show takes this one's place: then unsaved changes are asked about, as when opening a file.
    if (!version.sameShow && !(await app.mayReplace())) return;
    busy = true;
    const done = await app.load(() => api.goBackTo(version.file));
    busy = false;
    if (done) onclose();
  }
</script>

<Modal title={t("versions.title")} width={620} submit={version && !version.sameShow ? t("versions.openOther") : t("versions.submit")} disabled={!version || busy} {busy} {onclose} onsubmit={goBack}>
  <p class="muted small">{t("versions.intro")}</p>
  {#if versions?.length}
    <div class="versions" role="radiogroup" aria-label={t("versions.title")}>
      {#each versions as v (v.file)}
        <label class={{ chosen: chosen === v.file }}>
          <input type="radio" name="version" value={v.file} bind:group={chosen} />
          <span><b>{when(v.at)}</b>
            <span class="muted small">{v.sameShow ? t("versions.changed", { what: difference(v.changed) }) : t("versions.otherShow", { name: v.name })}</span></span>
        </label>
      {/each}
    </div>
  {:else if versions}
    <p>{t("versions.none")}</p>
  {/if}
</Modal>

<style>
  .versions { display: grid; gap: 6px; }
  label { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; cursor: pointer; }
  label.chosen { border-color: var(--accent); }
  input { margin-top: 3px; flex: none; }
  label > span { display: grid; gap: 3px; min-width: 0; overflow-wrap: anywhere; }
</style>
