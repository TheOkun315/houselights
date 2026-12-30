<script lang="ts">
  // The pools of light on a plan: where each light lands, in its present colour, with a thin line from the light. On one canvas, like
  // the lights themselves (LightsPicture), and under them.
  import type { Fixture } from "./api";
  import { app } from "./app.svelte";
  import { nearest, wash } from "./landing";

  let { lights }: {
    /** Colours to show instead of the present ones: a preview. */
    lights?: Record<string, { color: string; brightness: number }>;
  } = $props();

  const landing = $derived(app.show.fixtures.filter((f): f is Fixture & { lands: NonNullable<Fixture["lands"]> } => !!f.lands));
  let canvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);
  /** The wash is worked out in dots of 4 by 4 pixels and drawn larger: it is soft, and this way 100 lights take a millisecond. */
  const DOT = 4;
  const small = document.createElement("canvas");
  let dots: ImageData | undefined;

  $effect(() => {
    const g = canvas?.getContext("2d");
    if (!g || !canvas || !width || !height) return;
    const [w, h] = [Math.round(width), Math.round(height)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    g.clearRect(0, 0, w, h);
    const now = lights ?? app.live?.fixtures;
    const pools = landing.map((f) => {
      const view = now?.[f.id];
      return { light: f, ...f.lands, level: Math.min(1, Math.max(0, view?.brightness ?? 0)),
        color: [1, 3, 5].map((at) => parseInt((view?.color ?? "#ffffff").slice(at, at + 2), 16)) };
    }).filter((p) => p.level > 0.01);
    if (!pools.length) return;
    const [sw, sh] = [Math.max(1, Math.ceil(w / DOT)), Math.max(1, Math.ceil(h / DOT))];
    if (dots?.width !== sw || dots.height !== sh) {
      [small.width, small.height] = [sw, sh];
      dots = new ImageData(sw, sh);
    }
    wash(pools, sw, sh, dots.data);
    small.getContext("2d")!.putImageData(dots, 0, 0);
    g.imageSmoothingEnabled = true;
    g.imageSmoothingQuality = "high";
    g.drawImage(small, 0, 0, w, h);
    g.lineWidth = 1;
    for (const { light, x, y, color, level } of pools) {
      const from = nearest([light, ...(light.copies ?? [])], light.lands);
      g.strokeStyle = `rgba(${color}, ${0.22 * level})`;
      g.beginPath();
      g.moveTo(from.x * w, from.y * h);
      g.lineTo(x * w, y * h);
      g.stroke();
    }
  });
</script>

{#if landing.length}<canvas bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true"></canvas>{/if}

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; will-change: transform; animation: appear .55s; }
  @keyframes appear { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { canvas { animation: none; } }
</style>
