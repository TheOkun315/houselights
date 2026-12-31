<script lang="ts">
  // Stage › Where lights land: over the plan. Pull a spot out of a light and let it go where its light falls; pull a spot to move it, its
  // edge to make it bigger. The lights themselves stay where they are.
  import type { Fixture, Landing } from "./api";
  import { app } from "./app.svelte";
  import { HEIGHT, LEAST_SIZE, MOST_SIZE, USUAL_SIZE, nearest, pulled, sizeTo } from "./landing";
  import { t, tn } from "./i18n.svelte";

  let { picked = $bindable([]) }: { /** The lights whose spots are picked. */ picked: string[] } = $props();

  /** A new spot is as big as the last one that was made or sized: a row of the same lights needs no numbers. */
  let usual = $state(USUAL_SIZE);

  type Point = { x: number; y: number };
  type Drag = { ids: string[]; from: Point; at: Point; start: Point[]; edge: boolean; moved: boolean };
  let layer: HTMLElement;
  let drag = $state<Drag>();
  const show = $derived(app.show);
  const lightOf = (id: string) => show.fixtures.find((f) => f.id === id);

  /** Where each light lands as things are now, following the drag. */
  const spots = $derived.by(() => {
    const out = new Map<string, Landing>();
    for (const f of show.fixtures) if (f.lands) out.set(f.id, f.lands);
    if (drag?.moved) {
      const d = drag;
      if (d.edge) for (const id of d.ids) out.set(id, { ...out.get(id)!, size: sizeTo(out.get(d.ids[0])!, d.at) });
      else pulled(d.start, { x: d.at.x - d.from.x, y: d.at.y - d.from.y }).forEach((p, i) => out.set(d.ids[i], { size: usual, ...out.get(d.ids[i]), ...p }));
    }
    return out;
  });

  const point = (e: PointerEvent): Point => {
    const box = layer.getBoundingClientRect();
    return { x: (e.clientX - box.left) / box.width, y: (e.clientY - box.top) / box.height };
  };

  function press(e: PointerEvent, f: Fixture, from: Point, edge = false) {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).focus({ preventScroll: true });
    if (e.shiftKey || e.metaKey) {
      picked = picked.includes(f.id) ? picked.filter((id) => id !== f.id) : [...picked, f.id];
      return;
    }
    if (!picked.includes(f.id)) picked = [f.id];
    const ids = [f.id, ...picked.filter((id) => id !== f.id)].filter((id) => lightOf(id) && (!edge || lightOf(id)!.lands));
    const at = point(e);
    layer.setPointerCapture(e.pointerId);
    // A new spot is pulled out of its light; one that is there is moved from where it is.
    drag = { ids, from: at, at, start: ids.map((id) => { const l = lightOf(id)!; return l.lands ?? (id === f.id ? from : { x: l.x, y: l.y }); }), edge, moved: false };
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const at = point(e);
    if (!drag.moved && Math.hypot(at.x - drag.from.x, at.y - drag.from.y) < 0.008) return;
    drag = { ...drag, at, moved: true };
  }

  async function drop() {
    const d = drag;
    if (d?.moved && d.edge) usual = spots.get(d.ids[0])!.size;
    if (d?.moved) await put(new Map(d.ids.map((id) => [id, spots.get(id)!])));
    if (drag === d) drag = undefined;
  }

  const put = (all: Map<string, Landing | null>) => app.edit((s) => {
    for (const f of s.fixtures) {
      const lands = all.get(f.id);
      if (lands) f.lands = { ...lands };
      else if (lands === null) delete f.lands;
    }
  });

  const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  /** Without a mouse: Return puts a spot just below its light, the arrows move it, Delete takes it away. */
  function key(e: KeyboardEvent, f: Fixture) {
    const arrow = ARROWS[e.key];
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      picked = [f.id];
      if (!f.lands) void put(new Map([[f.id, { x: f.x, y: Math.min(1, f.y + 0.15), size: usual }]]));
    } else if (arrow && f.lands && !e.metaKey && !e.altKey && !e.ctrlKey) {
      e.preventDefault();
      const by = e.shiftKey ? 0.05 : 0.01, ids = (picked.includes(f.id) ? picked : [f.id]).filter((id) => lightOf(id)?.lands);
      const to = pulled(ids.map((id) => lightOf(id)!.lands!), { x: arrow[0] * by, y: arrow[1] * by });
      void put(new Map(ids.map((id, i) => [id, { ...lightOf(id)!.lands!, ...to[i] }])));
    } else if ((e.key === "Backspace" || e.key === "Delete") && f.lands) {
      e.preventDefault();
      takeAway();
    }
  }

  const chosen = $derived(picked.map(lightOf).filter((f): f is Fixture => !!f?.lands));
  export const takeAway = () => void put(new Map(chosen.map((f) => [f.id, null])));
  export const resize = (size: number) => {
    usual = Math.min(MOST_SIZE, Math.max(LEAST_SIZE, size));
    void put(new Map(chosen.map((f) => [f.id, { ...f.lands!, size: usual }])));
  };
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the lights and spots in it are buttons) -->
<div class="layer" bind:this={layer} onpointermove={move} onpointerup={drop} onpointercancel={() => (drag = undefined)} onpointerdown={(e) => { e.stopPropagation(); picked = []; }}>
  <svg aria-hidden="true" preserveAspectRatio="none" viewBox="0 0 1 1">
    {#each show.fixtures as f (f.id)}
      {const to = $derived(spots.get(f.id))}
      {#if to}
        {const from = $derived(nearest([f, ...(f.copies ?? [])], to))}
        <line class={{ on: picked.includes(f.id) }} x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
      {/if}
    {/each}
  </svg>
  {#each show.fixtures as f (f.id)}
    {const at = $derived(spots.get(f.id))}
    {#each [f, ...(f.copies ?? [])] as place, i (i)}
      <button class={["light", { on: picked.includes(f.id), waiting: !at }]} tabindex={i ? -1 : 0} style:left="{place.x * 100}%" style:top="{place.y * 100}%"
        aria-label={t(at ? "landing.lightHas" : "landing.lightHasNot", { name: f.name })} title={f.description ? `${f.name}: ${f.description}` : f.name}
        onpointerdown={(e) => press(e, f, { x: place.x, y: place.y })} onkeydown={(e) => key(e, f)}></button>
    {/each}
  {/each}
  {#each show.fixtures as f (f.id)}
    {const at = $derived(spots.get(f.id))}
    {#if at}
      <button class={["spot", { on: picked.includes(f.id) }]} style:left="{at.x * 100}%" style:top="{at.y * 100}%" style:width="{at.size * 200}%" style:height="{at.size * HEIGHT * 200}%"
        aria-label={t("landing.spotOf", { name: f.name })} onpointerdown={(e) => press(e, f, at)} onkeydown={(e) => key(e, f)}>
        <span>{f.name}</span>
        {#if picked.includes(f.id)}<i role="presentation" onpointerdown={(e) => press(e, f, at, true)}></i>{/if}
      </button>
    {/if}
  {/each}
  <p class="count" aria-live="polite">{tn("landing.count", show.fixtures.filter((f) => f.lands).length, { of: show.fixtures.length })}</p>
</div>

<style>
  .layer { position: absolute; inset: 0; z-index: 6; touch-action: none; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  line { stroke: #7f8a99; stroke-width: 1px; vector-effect: non-scaling-stroke; stroke-dasharray: 3 4; }
  line.on { stroke: var(--accent); }
  button { position: absolute; min-height: 0; padding: 0; translate: -50% -50%; background: none; touch-action: none; }
  .light { width: 34px; height: 34px; border: 2px solid #0000; border-radius: 50%; cursor: grab; }
  .light.waiting { border: 2px dashed #7f8a99; }
  .light:hover, .light.on { border: 2px solid var(--accent); }
  .spot { display: grid; place-items: center; border: 1px dashed #aab4c2; border-radius: 50%; cursor: move; background: #ffffff0d; }
  .spot:hover { background: #ffffff1a; }
  .spot.on { border: 2px solid var(--accent); z-index: 1; }
  .spot span { padding: 0 4px; border-radius: 4px; background: #10151cc8; color: #e0e5ec; font-size: 11px; line-height: 14px; pointer-events: none; }
  .spot i { position: absolute; right: -7px; top: calc(50% - 7px); width: 14px; height: 14px; border-radius: 50%; background: var(--accent); cursor: ew-resize; }
  button:focus-visible { outline: 2px solid #fff; outline-offset: 2px; }
  .count { position: absolute; left: 8px; top: 8px; margin: 0; padding: 4px 8px; border-radius: 4px; background: #111317ee; font-size: 12px; pointer-events: none; }
</style>
