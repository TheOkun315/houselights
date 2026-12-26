<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { app } from "./app.svelte";
  import { t, tn } from "./i18n.svelte";

  // Shown for 5 seconds when HouseLights opens, over a window that is already working: the lights, phones and panels
  // start behind it, and panels connect while it shows. A click or any key ends it (the key does nothing else, so a
  // Space meant to skip it never presses GO).
  const SHOW_FOR = 5000;
  let open = $state(true);
  let version = $state("");

  onMount(() => {
    getVersion().then((v) => (version = v)).catch(() => {});
    const timer = setTimeout(() => (open = false), SHOW_FOR);
    return () => clearTimeout(timer);
  });

  function skip(e: Event) {
    if (!open) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    open = false;
  }

  type Seen = { name: string; how: string };
  // Every panel that is working now, on USB or on Wi-Fi, once each.
  const panels = $derived.by<Seen[]>(() => {
    const seen: Seen[] = [];
    const ids = new Set<string>();
    for (const p of app.status.panels) {
      if (p.id) ids.add(p.id);
      seen.push({ name: p.name || t("splash.panel"), how: t("splash.usb") });
    }
    for (const w of app.status.wifiPanels ?? []) {
      if (w.seconds >= 5 || (w.id && ids.has(w.id))) continue;
      if (w.id) ids.add(w.id);
      seen.push({ name: w.name || t("splash.panel"), how: t("splash.wifi") });
    }
    return seen;
  });
  const phones = $derived(app.status.web.state === "listening");
  const beta = $derived(version.startsWith("0."));
</script>

<svelte:window onkeydowncapture={skip} />

{#if open}
  <!-- Any key skips it too, see svelte:window. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="splash" role="status" aria-label={t("splash.starting")} onclick={skip} out:fade={{ duration: 300 }}>
    <img src="/logo.png" alt="" width="128" height="128" />
    <h1>HouseLights</h1>
    <p class="version">{version ? t(beta ? "splash.versionBeta" : "splash.version", { version }) : " "}</p>
    <p class="show">{app.show.name}</p>
    <ul>
      {#each panels as panel, i (i)}
        <li in:fade={{ duration: 200 }}><span class="dot"></span>{panel.name}<small>{panel.how}</small></li>
      {/each}
    </ul>
    <p class="status">
      {panels.length ? tn("splash.connected", panels.length) : t("splash.waiting")}
      {#if phones} {t("splash.phoneOn")}{/if}
    </p>
    <p class="hint">{t("splash.hint")}</p>
  </div>
{/if}

<style>
  .splash {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: radial-gradient(circle at 50% 35%, #1c2230 0%, #111317 60%);
    color: #d6d8dc;
    text-align: center;
    cursor: default;
  }
  img { filter: drop-shadow(0 0 28px rgba(255, 190, 90, 0.35)); animation: glow 3s ease-in-out; }
  h1 { margin: 10px 0 0; font-size: 34px; letter-spacing: 0.02em; }
  .version { margin: 0; color: #8a8f98; min-height: 1.2em; }
  .show { margin: 14px 0 6px; font-size: 16px; }
  ul { list-style: none; margin: 0; padding: 0; min-height: 26px; display: flex; flex-wrap: wrap; justify-content: center; gap: 6px 14px; max-width: 640px; }
  li { display: flex; align-items: center; gap: 6px; font-size: 13px; }
  li small { color: #8a8f98; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: #4cd07d; box-shadow: 0 0 8px #4cd07d; }
  .status { margin: 6px 0 0; color: #8a8f98; font-size: 13px; }
  .hint { position: absolute; bottom: 28px; margin: 0; color: #8a8f98; font-size: 12px; }
  @keyframes glow { from { opacity: 0; transform: scale(0.94); } to { opacity: 1; transform: scale(1); } }
  @media (prefers-reduced-motion: reduce) { img { animation: none; } }
</style>
