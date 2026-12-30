<script lang="ts">
  // The pools of light on a plan: where each light lands, in its present colour, with a thin line from the light. On one canvas, like
  // the lights themselves (LightsPicture), and under them.
  import type { Fixture } from "./api";
  import { app } from "./app.svelte";
  import { HEIGHT, nearest } from "./landing";

  let { lights }: {
    /** Colours to show instead of the present ones: a preview. */
    lights?: Record<string, { color: string; brightness: number }>;
  } = $props();

  /** Pools are soft, so half as fine as the page is plenty: a sixteenth of the work of a sharp picture on a Mac's screen (100 lights on
   * Stage took 18 ms each time, 28 Dec). */
  const pixels = 0.5;
  /** The middle of one pool at full. The whole picture is see-through on top of that (its opacity, below): one light comes to about a third,
   * and any number of them on one place never to more than 60% (Sam, 29 Dec: a tint, not a solid colour). */
  const MIDDLE = 0.55;
  const BELL = [[0, 1], [0.25, 0.86], [0.5, 0.52], [0.75, 0.17], [1, 0]];
  const landing = $derived(app.show.fixtures.filter((f): f is Fixture & { lands: NonNullable<Fixture["lands"]> } => !!f.lands));
  let canvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);

  $effect(() => {
    const g = canvas?.getContext("2d");
    if (!g || !canvas || !width || !height) return;
    const [w, h] = [Math.round(width * pixels), Math.round(height * pixels)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, w, h);
    // Light on light gets lighter, as on a stage, but never solid: added up, three blue ones hid what is drawn under them.
    g.globalCompositeOperation = "screen";
    for (const f of landing) {
      const view = (lights ?? app.live?.fixtures)?.[f.id];
      const level = Math.min(1, Math.max(0, view?.brightness ?? 0));
      if (level <= 0.01) continue;
      const color = [1, 3, 5].map((at) => parseInt((view?.color ?? "#ffffff").slice(at, at + 2), 16));
      const { x, y, size } = f.lands;
      const from = nearest([f, ...(f.copies ?? [])], f.lands);
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.strokeStyle = `rgba(${color}, ${0.35 * level})`;
      g.lineWidth = 0.75;
      g.beginPath();
      g.moveTo(from.x * w, from.y * h);
      g.lineTo(x * w, y * h);
      g.stroke();
      g.setTransform(size * w, 0, 0, size * HEIGHT * h, x * w, y * h);
      const pool = g.createRadialGradient(0, 0, 0, 0, 0, 1);
      // As a bell: strongest in the middle, and no edge to be seen.
      for (const [at, part] of BELL) pool.addColorStop(at, `rgba(${color}, ${MIDDLE * part * level})`);
      g.fillStyle = pool;
      g.beginPath();
      g.arc(0, 0, 1, 0, 2 * Math.PI);
      g.fill();
    }
    g.globalCompositeOperation = "source-over";
  });
</script>

{#if landing.length}<canvas bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true"></canvas>{/if}

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; opacity: .6; will-change: transform; animation: appear .55s; }
  @keyframes appear { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { canvas { animation: none; } }
</style>
