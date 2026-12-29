<script lang="ts">
  // Calculated stage preview, without fixture feedback. Arranging is on Stage.
  import { app, percent } from "./app.svelte";
  import { t } from "./i18n.svelte";
  import LandingPicture from "./LandingPicture.svelte";
  import LightsPicture, { looksOf, spaceOf, type Place } from "./LightsPicture.svelte";

  let { height = 240, preview, only = false }: {
    height?: number;
    /** What a press would leave on stage, shown instead of the present look, and the name of what would be pressed. */
    preview?: { name: string; lights: Record<string, { color: string; brightness: number }> };
    /** Only the preview: nothing about the stage as it is now. */
    only?: boolean;
  } = $props();
  const show = $derived(app.seen);
  /** Smaller than on Stage, so a whole rig fits in a strip under the buttons. */
  const SCALE = 0.72;
  const places = $derived<Place[]>(show.fixtures.flatMap((f) => {
    const looks = looksOf(f);
    return [f, ...(f.copies ?? [])].map(({ x, y }) => ({ id: f.id, x, y, ...looks }));
  }));

  const broken = $derived(show.fixtures.filter((f) => f.outOfOrder).map((f) => f.name));

  let view: HTMLElement;
  /** What the light under the pointer is, and how bright. */
  let tip = $state("");
  function point(e: PointerEvent) {
    const box = view.getBoundingClientRect();
    const near = (p: Place) => {
      const space = spaceOf(p);
      return Math.abs(e.clientX - box.left - p.x * box.width) <= (space.w * SCALE) / 2 && Math.abs(e.clientY - box.top - p.y * box.height) <= (space.h * SCALE) / 2;
    };
    const id = places.findLast(near)?.id;
    const f = show.fixtures.find((f) => f.id === id);
    const level = percent((preview?.lights ?? app.live?.fixtures)?.[id ?? ""]?.brightness ?? 0);
    if (!f) tip = "";
    else tip = f.description ? t("stageView.lightTitleDescribed", { name: f.name, description: f.description, level }) : t("stageView.lightTitle", { name: f.name, level });
  }
</script>

<div class={["view", { preview }]} bind:this={view} style:height="{height}px" role="img" aria-label={t("stageView.preview")} title={tip || undefined} onpointermove={point}>
  {#each show.stage as o (o.id)}
    <div class="object" style:left="{o.x * 100}%" style:top="{o.y * 100}%" style:width="{o.width * 100}%" style:height="{o.height * 100}%"><span>{o.label}</span></div>
  {/each}
  {#if app.view === "above"}<LandingPicture lights={preview?.lights} />{/if}
  <LightsPicture {places} scale={SCALE} outline="#7a8594" glow={{ reach: 14, strength: 0.9 }} lights={preview?.lights} />
  {#if preview && !only}<b class="before">{t("stageView.previewOf", { name: preview.name })}</b>{/if}
  <div class="notices" aria-live="polite">
    {#if !only && app.live && !app.live.live}<span>{t("stageView.held")}</span>{/if}
    {#if !only && app.status.output.connection.state !== "connected"}<span>{t("stageView.noInterface")}</span>{/if}
    {#if !only && (Object.keys(app.live?.tests ?? {}).length || app.live?.universeTests?.some((tests) => Object.keys(tests).length))}<span>{t("stageView.channelTests")}</span>{/if}
    {#if broken.length}<span>{t("stageView.outOfOrder", { names: broken.join(", ") })}</span>{/if}
  </div>
  {#if !show.fixtures.length}<p class="empty">{t("stageView.empty")}</p>{/if}
</div>

<style>
  .notices { position: absolute; top: 8px; left: 8px; z-index: 1; display: grid; gap: 4px; font-size: 12px; }
  .notices span { background: #111317ee; color: var(--text); padding: 4px 8px; border-radius: 4px; }
  .view { position: relative; border: 1px solid var(--line); border-radius: 9px; background: var(--stage-bg); box-shadow: inset 0 1px 0 var(--edge); overflow: hidden; }
  /* Never to be taken for the stage as it is now. */
  .preview { outline: 2px dashed var(--accent); outline-offset: -2px; }
  .before { position: absolute; right: 8px; bottom: 8px; z-index: 1; max-width: calc(100% - 16px); padding: 5px 10px; border-radius: 5px; background: var(--accent); color: #1b1405;
            font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; pointer-events: none; }
  /* The drawings of the other view come up while the lights slide there. */
  .object { animation: appear .55s; }
  @keyframes appear { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .object { animation: none; } }
  .object { position: absolute; border: 1px solid #3a3f46; border-radius: 5px; background: #23272c66; color: #9aa5b4; font-size: 11px;
            display: grid; place-items: end center; padding: 3px; pointer-events: none; }
  .empty { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; }
  .notices span { border: 1px solid #ffffff14; box-shadow: 0 2px 8px #0003; }
</style>
