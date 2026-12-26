<script lang="ts">
  // The levels under Monitor's channel buttons, on one canvas that draws only those that changed. As text in the buttons,
  // each new number had the browser lay out and paint the whole grid again (24 Dec).
  import { devicePixelRatio } from "svelte/reactivity/window";

  let { channels, levels, used }: { channels: number[]; levels: number[]; used: (channel: number) => boolean } = $props();

  /** The grid as `.cells` in Monitor lays it out. */
  const [CELL, TALL, GAP] = [42, 42, 4];
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  const columns = $derived(Math.max(1, Math.floor((width + GAP) / (CELL + GAP))));
  const height = $derived(Math.ceil(channels.length / columns) * (TALL + GAP) - GAP);
  /** What each place shows, to leave alone those that still do. */
  let shown: string[] = [];

  $effect(() => {
    const pixels = devicePixelRatio.current ?? 1;
    const g = canvas.getContext("2d");
    if (!g || !width) return;
    const [w, h] = [Math.round(width * pixels), Math.round(height * pixels)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height, shown] = [w, h, []];
    const style = getComputedStyle(canvas);
    const wide = (width - GAP * (columns - 1)) / columns;
    g.setTransform(pixels, 0, 0, pixels, 0, 0);
    g.textAlign = "center";
    channels.forEach((channel, place) => {
      const level = levels[channel] ?? 0;
      const now = `${channel} ${level} ${used(channel)}`;
      if (shown[place] === now) return;
      shown[place] = now;
      const [x, y] = [(place % columns) * (wide + GAP), Math.floor(place / columns) * (TALL + GAP)];
      const bar = (TALL * level) / 255;
      g.clearRect(x, y, wide, TALL);
      g.save();
      g.beginPath();
      g.roundRect(x, y, wide, TALL, 4);
      g.clip();
      g.fillStyle = "#17191c";
      g.fillRect(x, y, wide, TALL - bar);
      g.fillStyle = "#ffb84d66";
      g.fillRect(x, y + TALL - bar, wide, bar);
      g.restore();
      g.fillStyle = used(channel) ? style.color : level ? "#a3aab3" : "#87909b";
      g.font = `${level ? 600 : 400} 14px ${style.fontFamily}`;
      g.fillText(String(level), x + wide / 2, y + 34);
    });
  });
</script>

<canvas bind:this={canvas} bind:clientWidth={width} style:height="{height}px" aria-hidden="true"></canvas>

<style>
  /* In a layer of its own: else the 512 buttons over it are painted again with it. */
  canvas { position: absolute; top: 0; left: 0; width: 100%; color: var(--text); pointer-events: none; will-change: transform; }
</style>
