<script lang="ts">
  // One light turned out too bright, or the wrong white, in every scene: puts the selected lights, as they are now, into
  // several scenes at once.
  import * as api from "./api";
  import type { Part } from "./api";
  import { app, channelsOf, percent } from "./app.svelte";
  import { t, tn } from "./i18n.svelte";
  import Modal from "./Modal.svelte";

  let { onclose, ondone }: { onclose: () => void; ondone: (scenes: number) => void } = $props();

  const lights = app.show.fixtures.filter((f) => app.selected.includes(f.id));
  const PART_IDS: Part[] = ["intensity", "color", "position", "other"];
  /** Only the kinds of channel these lights have. */
  const offered = PART_IDS.filter((p) => p === "intensity" || lights.some((f) => channelsOf(f.profile).some((c) => app.partOf(f.id, c.name) === p)));
  let parts = $state<Part[]>(["intensity"]);
  let ticked = $state<string[]>([]);

  /** The scenes that have one of them on. The engine says which: it changes just these. */
  let rows = $state.raw<api.InScene[]>();
  $effect(() => {
    api.scenesUsing(lights.map((f) => f.id)).then((found) => (rows = found), () => (rows = []));
  });
  const name = (id: string) => app.show.scenes.find((s) => s.id === id)?.name ?? id;
  const range = (low: number, high: number) => (percent(low) === percent(high) ? percent(low) : `${percent(low)} – ${percent(high)}`);
  const now = lights.map((f) => app.lights[f.id]?.brightness ?? 0);
  const all = $derived(ticked.length === rows?.length);

  async function save() {
    let changed = 0;
    const saved = await app.load(async () => {
      const [show, count] = await api.recordInto({ scenes: [...ticked], fixtures: lights.map((f) => f.id), parts: [...parts] }, app.aside);
      changed = count;
      return show;
    });
    if (saved) ondone(changed), onclose();
  }
</script>

<Modal title={t("into.title")} submit={tn("into.button", ticked.length)} disabled={!ticked.length || !parts.length} {onclose} onsubmit={save}>
  <p><i class="dot" style:background={app.lights[lights[0].id]?.color}></i><b>{lights.length === 1 ? lights[0].name : tn("inspector.lights", lights.length)}</b> <span class="muted">{t("into.now", { level: range(Math.min(...now), Math.max(...now)) })}</span></p>
  <div class="field">
    <span>{t("into.what")}</span>
    <div class="row">
      {#each offered as part (part)}
        <label class="row"><input type="checkbox" bind:group={parts} value={part} /> <span>{t(`parts.${part}`)}</span></label>
      {/each}
    </div>
  </div>
  {#if rows?.length}
    <div class="field">
      <div class="row"><span class="grow">{t("into.scenes")}</span><button type="button" class="quiet" onclick={() => (ticked = all ? [] : rows!.map((r) => r.scene))}>{t(all ? "into.none" : "into.all")}</button></div>
      <div class="scenes">
        {#each rows as { scene, color, low, high } (scene)}
          <label><input type="checkbox" bind:group={ticked} value={scene} /><span class="name">{name(scene)}</span>
            <i class="dot" style:background={color}></i><span class="muted level">{range(low, high)}</span></label>
        {/each}
      </div>
    </div>
    <p class="muted small">{t("into.help")}</p>
  {:else if rows}
    <p class="muted">{t("into.nowhere")}</p>
  {/if}
</Modal>

<style>
  input[type="checkbox"] { min-height: 0; accent-color: var(--accent); }
  p { margin: 0; }
  .scenes { max-height: 300px; overflow-y: auto; border: 1px solid var(--line); border-radius: 7px; }
  .scenes label { display: grid; grid-template-columns: auto 1fr auto 92px; align-items: center; gap: 10px; padding: 7px 10px; }
  .scenes label + label { border-top: 1px solid var(--line); }
  .name { min-width: 0; overflow-wrap: anywhere; }
  .level { text-align: right; font-variant-numeric: tabular-nums; }
  .dot { display: inline-block; width: 12px; height: 12px; margin-right: 6px; border: 1px solid #0006; border-radius: 50%; vertical-align: -1px; }
</style>
