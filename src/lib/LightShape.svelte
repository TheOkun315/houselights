<script lang="ts" module>
  import type { Fixture, Shape } from "./api";
  import { t } from "./i18n.svelte";

  /** A rectangle with round corners. A circle is one whose corners are half its size. */
  export type Part = { x: number; y: number; w: number; h: number; r: number };
  /** A light as seen from above, lying down, as on a lighting plot: its size and parts in pixels. */
  export type Drawing = { w: number; h: number; housing: Part[]; lenses: Part[]; faint: boolean };

  const box = (x: number, y: number, w: number, h: number, r: number): Part => ({ x, y, w, h, r });
  const circle = (x: number, y: number, r: number) => box(x - r, y - r, 2 * r, 2 * r, r);
  /** Space between the dots of a grid. */
  const DOT = 10;

  /** `sections`: parts of a bar that can each have their own colour. `grid`: dots across and down (4 x 2 when not
   *  given, as on the shape buttons), all lit together. */
  export function drawing(shape: Shape, sections = 1, grid = { across: 4, down: 2 }): Drawing {
    const draw = (w: number, h: number, housing: Part[], lenses: Part[], faint = false) => ({ w, h, housing, lenses, faint });
    switch (shape) {
      case "small":
        return draw(24, 24, [circle(12, 12, 11)], [circle(12, 12, 7.5)]);
      case "bar": {
        // One lens per section, or six for a bar with one.
        const count = sections > 1 ? Math.min(sections, 12) : 6;
        const [step, wide] = [60 / count, count > 6 ? 4 : 7];
        return draw(68, 18, [box(1, 1, 66, 16, 3)], Array.from({ length: count }, (_, i) => box(4 + step * (i + 0.5) - wide / 2, 4.5, wide, 9, 2)));
      }
      case "strip":
        return draw(100, 10, [box(0.75, 1, 98.5, 8, 2)], Array.from({ length: 13 }, (_, i) => circle(6 + i * 7, 5, 2)));
      case "movingHead":
        return draw(34, 34, [box(1, 1, 32, 32, 6), circle(17, 17, 12)], [circle(17, 17, 8)]);
      case "spot":
        return draw(42, 18, [box(1, 3, 26, 12, 2), box(25, 1, 16, 16, 3)], [circle(33, 9, 5.5)]);
      case "dots": {
        // Mostly light: its outline stays faint.
        const [w, h] = [grid.across * DOT + 2, grid.down * DOT + 2];
        const dots = Array.from({ length: grid.across * grid.down }, (_, i) => circle(1 + DOT / 2 + (i % grid.across) * DOT, 1 + DOT / 2 + Math.floor(i / grid.across) * DOT, 3.4));
        return draw(w, h, [box(0.5, 0.5, w - 1, h - 1, 4)], dots, true);
      }
      default:
        return draw(34, 34, [box(0.5, 13, 5, 8, 1.5), box(28.5, 13, 5, 8, 1.5), circle(17, 17, 14)], [circle(17, 17, 10)]);
    }
  }

  /** The shapes' names in the chosen language. Getters, so that they follow a change of language. */
  export const SHAPE_NAMES: Record<Shape, string> = {
    get round() { return t("shape.round"); },
    get small() { return t("shape.small"); },
    get bar() { return t("shape.bar"); },
    get strip() { return t("shape.strip"); },
    get movingHead() { return t("shape.movingHead"); },
    get spot() { return t("shape.spot"); },
    get dots() { return t("shape.dots"); },
  };

  /** Only these look different standing up. */
  export const TURNS: Shape[] = ["bar", "strip", "spot"];
  export const isTurned = (f: Fixture) => !!f.upright && TURNS.includes(f.shape);
</script>

<script lang="ts">
  // The symbol of a kind of light. The page styles `.housing` and `.lens`. Lights in their colours on a plan are drawn
  // by LightsPicture.
  let { shape }: { shape: Shape } = $props();

  const d = $derived(drawing(shape));
</script>

{#snippet part(p: Part, kind: string)}<rect class={kind} x={p.x} y={p.y} width={p.w} height={p.h} rx={p.r} />{/snippet}

<svg viewBox="0 0 {d.w} {d.h}" width={d.w} height={d.h} aria-hidden="true">
  {#each d.housing as p, i (i)}{@render part(p, d.faint ? "housing faint" : "housing")}{/each}
  {#each d.lenses as p, i (i)}{@render part(p, "lens")}{/each}
</svg>

<style>
  .faint { opacity: 0.35; }
</style>
