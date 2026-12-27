<script lang="ts" module>
  import type { Fixture } from "./api";
  import { app } from "./app.svelte";
  import { drawing, isTurned, type Drawing, type Part } from "./LightShape.svelte";

  /** A light on a plan: its middle as a part of the plan's width and height. */
  export type Place = { id: string; x: number; y: number; drawing: Drawing; turned: boolean; broken?: boolean; selected?: boolean };

  /** How a light is drawn. A bar has one lens per section, counted from its red channels. */
  export function looksOf(f: Fixture) {
    const sections = app.profile(f.profile)?.channels.filter((c) => c.role === "red" && !c.fineOf).length;
    return { drawing: drawing(f.shape, sections, f.dots ?? undefined), turned: isTurned(f), broken: f.outOfOrder };
  }

  /** The space it takes, standing up or not. */
  export const spaceOf = ({ drawing: { w, h }, turned }: Pick<Place, "drawing" | "turned">) => (turned ? { w: h, h: w } : { w, h });
</script>

<script lang="ts">
  // Every light on a plan in its present colour, on one canvas that is drawn again when they change. As elements of the
  // page, each with a glow of its own, 32 moving lights took more than twice the work and 160 MB more memory: too much
  // for a small Mac that runs ProPresenter as well (24 Dec).
  import { devicePixelRatio } from "svelte/reactivity/window";

  let { places, scale = 1, outline, glow, lights }: {
    places: Place[];
    /** Colours to show instead of the present ones: a preview. */
    lights?: Record<string, { color: string; brightness: number }>;
    scale?: number;
    /** The housings' edge. */
    outline: string;
    /** At full: how far it reaches, in pixels, and how strong it is. */
    glow: { reach: number; strength: number };
  } = $props();

  const HOUSING = "#2a2e34";
  const DARK = [0x15, 0x17, 0x1a];
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);

  const parts = (g: CanvasRenderingContext2D, list: Part[]) => {
    g.beginPath();
    for (const p of list) g.roundRect(p.x, p.y, p.w, p.h, p.r);
  };

  /** `x`, `y`: its middle, in the canvas's own pixels. */
  function draw(g: CanvasRenderingContext2D, place: Place, pixels: number, accent: string, x = place.x * width * pixels, y = place.y * height * pixels) {
    const { drawing: d, selected } = place;
    const view = (lights ?? app.live?.fixtures)?.[place.id];
    const level = Math.min(1, Math.max(0, view?.brightness ?? 0));
    const color = [1, 3, 5].map((at) => parseInt((view?.color ?? "#ffffff").slice(at, at + 2), 16));
    const size = scale * pixels;
    g.setTransform(size, 0, 0, size, x, y);
    if (place.turned) g.rotate(Math.PI / 2);
    g.translate(-d.w / 2, -d.h / 2);
    if (level > 0) {
      // The glow is the shadow of the whole light, or of a grid's dots.
      g.shadowColor = `rgba(${color}, ${glow.strength * level})`;
      g.shadowBlur = 2 * glow.reach * level * size;
      g.fillStyle = HOUSING;
      parts(g, d.faint ? d.lenses : d.housing);
      g.fill();
      g.shadowColor = "transparent";
    }
    g.globalAlpha = d.faint && !selected ? 0.35 : 1;
    g.fillStyle = HOUSING;
    g.strokeStyle = selected ? accent : outline;
    g.lineWidth = selected ? 2.5 : 1.5;
    for (const p of d.housing) {
      parts(g, [p]);
      g.fill();
      g.stroke();
    }
    g.globalAlpha = 1;
    g.fillStyle = `rgb(${color.map((c, i) => Math.round(c * level + DARK[i] * (1 - level)))})`;
    g.strokeStyle = "#0008";
    g.lineWidth = 0.75;
    parts(g, d.lenses);
    g.fill();
    g.stroke();
    if (place.broken) {
      // Out of order: crossed out, so nobody waits for it to come on.
      const arm = Math.min(d.w, d.h, 26) / 2;
      const [x, y] = [d.w / 2, d.h / 2];
      g.strokeStyle = "#ffb84d";
      g.lineWidth = 2.5;
      g.beginPath();
      for (const side of [1, -1]) { g.moveTo(x - arm, y - arm * side); g.lineTo(x + arm, y + arm * side); }
      g.stroke();
    }
  }

  /** One light drawn many times: painted once, then put in all its places. The glow is what takes the time. */
  let stamp: HTMLCanvasElement | undefined;
  function stampAll(g: CanvasRenderingContext2D, same: Place[], pixels: number, accent: string) {
    stamp ??= document.createElement("canvas");
    const side = 2 * Math.ceil((Math.hypot(same[0].drawing.w, same[0].drawing.h) / 2 + 2 * glow.reach + 4) * scale * pixels);
    if (stamp.width < side) stamp.width = stamp.height = side;
    const on = stamp.getContext("2d")!;
    on.setTransform(1, 0, 0, 1, 0, 0);
    on.clearRect(0, 0, stamp.width, stamp.height);
    draw(on, same[0], pixels, accent, side / 2, side / 2);
    g.setTransform(1, 0, 0, 1, 0, 0);
    for (const p of same) g.drawImage(stamp, 0, 0, side, side, Math.round(p.x * width * pixels) - side / 2, Math.round(p.y * height * pixels) - side / 2, side, side);
  }

  $effect(() => {
    const pixels = devicePixelRatio.current ?? 1;
    const g = canvas.getContext("2d");
    if (!g || !width || !height) return;
    const [w, h] = [Math.round(width * pixels), Math.round(height * pixels)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, w, h);
    const accent = places.some((p) => p.selected) ? getComputedStyle(canvas).color : "";
    for (let i = 0; i < places.length; ) {
      let next = i + 1;
      while (next < places.length && places[next].id === places[i].id && places[next].selected === places[i].selected) next++;
      if (next - i < 4) for (; i < next; i++) draw(g, places[i], pixels, accent);
      else stampAll(g, places.slice(i, next), pixels, accent);
      i = next;
    }
  });
</script>

<canvas bind:this={canvas} bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true"></canvas>

<style>
  /* In a layer of its own: else what lies over it is painted again with it. */
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; color: var(--accent); will-change: transform; }
</style>
