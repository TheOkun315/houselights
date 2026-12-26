<script lang="ts">
  import { percent } from "./app.svelte";
  import { t } from "./i18n.svelte";

  let { color, onpick }: { color: string; onpick: (color: string) => void } = $props();

  /** Hue left to right, white at the top to full colour at the bottom. */
  const place = $derived.by(() => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16) / 255);
    const high = Math.max(r, g, b);
    const range = high - Math.min(r, g, b);
    if (!range) return { hue: 0, saturation: 0 };
    const sector = high === r ? ((g - b) / range + 6) % 6 : high === g ? (b - r) / range + 2 : (r - g) / range + 4;
    return { hue: sector / 6, saturation: range / high };
  });

  function pick(e: PointerEvent) {
    const pad = e.currentTarget as HTMLElement;
    if (e.type === "pointerdown") pad.setPointerCapture(e.pointerId);
    else if (!pad.hasPointerCapture(e.pointerId)) return;
    const box = pad.getBoundingClientRect();
    const hue = Math.min(0.9999, Math.max(0, (e.clientX - box.left) / box.width)) * 6;
    const saturation = Math.min(1, Math.max(0, (e.clientY - box.top) / box.height));
    const part = (offset: number) => {
      const k = (offset + hue) % 6;
      const level = 1 - saturation * Math.max(0, Math.min(k, 4 - k, 1));
      return Math.round(level * 255).toString(16).padStart(2, "0");
    };
    onpick(`#${part(5)}${part(3)}${part(1)}`);
  }
</script>

<div class="pad" role="application" aria-label={t("colorPad.label")} onpointerdown={pick} onpointermove={pick}>
  <i style:left={percent(place.hue)} style:top={percent(place.saturation)} style:background={color}></i>
</div>

<style>
  .pad {
    position: relative;
    height: 130px;
    border-radius: 7px;
    touch-action: none;
    background: linear-gradient(#fff, #fff0), linear-gradient(to right, #f00, #ff0 16.67%, #0f0 33.33%, #0ff 50%, #00f 66.67%, #f0f 83.33%, #f00);
  }
  i { position: absolute; width: 18px; height: 18px; margin: -9px; border-radius: 50%; border: 2px solid #fff; box-shadow: 0 0 0 1px #0009; pointer-events: none; }
</style>
