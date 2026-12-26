<script lang="ts">
  import { percent } from "./app.svelte";
  import { t } from "./i18n.svelte";

  // Pan left and right, tilt up and down, for moving lights. Drag anywhere in the square, or use
  // the arrow keys.
  let { x, y, onmove }: {
    /** 0 to 1 each: pan from the left, tilt from the top. */
    x: number;
    y: number;
    onmove: (x: number, y: number) => void;
  } = $props();

  const within = (v: number) => Math.min(1, Math.max(0, v));

  function drag(e: PointerEvent) {
    const pad = e.currentTarget as HTMLElement;
    if (e.type === "pointerdown") {
      pad.setPointerCapture(e.pointerId);
      pad.focus();
    } else if (!pad.hasPointerCapture(e.pointerId)) return;
    const box = pad.getBoundingClientRect();
    onmove(within((e.clientX - box.left) / box.width), within((e.clientY - box.top) / box.height));
  }

  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.05 : 0.005;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    const by = moves[e.key];
    if (!by) return;
    e.preventDefault();
    onmove(within(x + by[0]), within(y + by[1]));
  }
</script>

<div class="stick" role="slider" tabindex="0" aria-label={t("joystick.label")} aria-valuetext={t("joystick.valueText", { pan: percent(x), tilt: percent(y) })} aria-valuenow={Math.round(x * 100)}
  onpointerdown={drag} onpointermove={drag} onkeydown={key}>
  <i class="ring"></i>
  <i class="knob" style:left={percent(x)} style:top={percent(y)}></i>
  <span class="label pan">{t("joystick.pan")}</span><span class="label tilt">{t("joystick.tilt")}</span>
</div>

<style>
  .stick { position: relative; aspect-ratio: 1; width: 100%; max-width: 220px; border-radius: 12px; touch-action: none; outline: none; cursor: crosshair;
    background: linear-gradient(var(--line), var(--line)) 50% 0 / 1px 100% no-repeat, linear-gradient(var(--line), var(--line)) 0 50% / 100% 1px no-repeat,
      radial-gradient(circle, #23272c, #121417 70%); border: 1px solid var(--line); }
  .stick:focus-visible { box-shadow: 0 0 0 2px var(--accent); }
  .ring { position: absolute; inset: 22%; border-radius: 50%; border: 1px dashed #3a3f46; pointer-events: none; }
  .knob { position: absolute; width: 26px; height: 26px; margin: -13px; border-radius: 50%; pointer-events: none;
    background: radial-gradient(circle at 35% 30%, #ffd08a, var(--accent) 45%, #8a5a18); box-shadow: 0 2px 8px #000c, 0 0 0 3px #0006; }
  .label { position: absolute; font-size: 11px; color: var(--muted); pointer-events: none; }
  .pan { bottom: 4px; right: 8px; }
  .tilt { top: 6px; left: 8px; }
</style>
