<script lang="ts">
  // An upright fader, like on a lighting desk. Drag it, click along it, or use the arrow keys.
  let { value, label, onchange }: {
    /** 0 to 1. */
    value: number;
    label: string;
    onchange: (value: number) => void;
  } = $props();

  function drag(e: PointerEvent) {
    const track = e.currentTarget as HTMLElement;
    if (e.type === "pointerdown") {
      track.setPointerCapture(e.pointerId);
      track.focus();
    } else if (!track.hasPointerCapture(e.pointerId)) return;
    // The knob travels between the ends of the slot, which sit inside the fader's box.
    const box = (track.querySelector(".travel") as HTMLElement).getBoundingClientRect();
    onchange(Math.min(1, Math.max(0, 1 - (e.clientY - box.top) / box.height)));
  }

  function key(e: KeyboardEvent) {
    const steps: Record<string, number> = { ArrowUp: 0.01, ArrowRight: 0.01, ArrowDown: -0.01, ArrowLeft: -0.01, PageUp: 0.1, PageDown: -0.1 };
    const to = e.key === "Home" ? 0 : e.key === "End" ? 1 : e.key in steps ? value + steps[e.key] : undefined;
    if (to === undefined) return;
    e.preventDefault();
    onchange(Math.min(1, Math.max(0, Math.round(to * 1000) / 1000)));
  }
</script>

<div class="fader" role="slider" tabindex="0" aria-label={label} aria-orientation="vertical" aria-valuemin={0} aria-valuemax={100}
  aria-valuenow={Math.round(value * 100)} onpointerdown={drag} onpointermove={drag} onkeydown={key}>
  <div class="travel">
    {#each [100, 75, 50, 25, 0] as mark (mark)}<span class="mark" style:bottom="{mark}%">{mark}</span>{/each}
    <div class="slot"><div class="fill" style:height="{value * 100}%"></div></div>
    <div class="cap" style:bottom="{value * 100}%"></div>
  </div>
</div>

<style>
  .fader { position: relative; width: 66px; height: 100%; min-height: 160px; touch-action: none; cursor: ns-resize; outline: none; border-radius: 8px; }
  .fader:focus-visible { box-shadow: 0 0 0 2px var(--accent); }
  .travel { position: absolute; inset: 12px 0; }
  .slot { position: absolute; left: 44px; top: 0; bottom: 0; width: 8px; margin-left: -4px; border-radius: 4px; background: #0d0e10; box-shadow: inset 0 0 0 1px var(--line); overflow: hidden; }
  .fill { position: absolute; bottom: 0; width: 100%; background: linear-gradient(to top, #b07a2a, var(--accent)); }
  /* The knob is as wide as a desk fader's, with a line across where the level reads. */
  .cap { position: absolute; left: 44px; width: 38px; height: 20px; margin: 0 0 -10px -19px; border-radius: 4px;
    background: linear-gradient(#5b626c, #2a2e34 45%, #1c1f23 55%, #3a3f46); border: 1px solid #000; box-shadow: 0 2px 6px #000a; pointer-events: none; }
  .cap::after { content: ""; position: absolute; left: 3px; right: 3px; top: 9px; height: 2px; background: #fff; border-radius: 1px; }
  .mark { position: absolute; left: 0; width: 22px; text-align: right; translate: 0 50%; font-size: 10.5px; color: var(--muted); font-variant-numeric: tabular-nums; pointer-events: none; }
</style>
