<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { app } from "$lib/app.svelte";
  import { loadLanguages, message, t } from "$lib/i18n.svelte";
  import Header from "$lib/Header.svelte";
  import MessagesHere from "$lib/MessagesHere.svelte";
  import ReadyNotice from "$lib/ReadyNotice.svelte";
  import Splash from "$lib/Splash.svelte";
  import Building from "$lib/screens/Building.svelte";
  import Devices from "$lib/screens/Devices.svelte";
  import { features } from "$lib/features.svelte";
  import FeatureOffer from "$lib/FeatureOffer.svelte";
  import SettingsDialog from "$lib/SettingsDialog.svelte";
  import Live from "$lib/screens/Live.svelte";
  import Monitor from "$lib/screens/Monitor.svelte";
  import Patch from "$lib/screens/Patch.svelte";
  import Remote from "$lib/screens/Remote.svelte";
  import Service from "$lib/screens/Service.svelte";
  import ServiceDialog from "$lib/ServiceDialog.svelte";
  import Stage from "$lib/screens/Stage.svelte";

  const screens = { Live, Stage, Building, Patch, Devices, Remote, Monitor };
  const Screen = $derived(screens[app.tab === "Building" && !features.on("building") ? "Live" : app.tab]);
  /** These two stay in use while editing is locked, and hide their editing instead. */
  const open = $derived(app.tab === "Live" || app.tab === "Building");
  let failure = $state("");

  onMount(() => {
    loadLanguages().then(() => app.connect()).catch((e) => (failure = message(String(e))));
  });
  /** Bugs in this window never reach the lights, but someone should see them. */
  const report = (reason: unknown) => (app.problem = t("page.windowError", { reason: String(reason) }));
</script>

<svelte:window onerror={(e: Event) => report(e instanceof ErrorEvent ? e.message : e.type)} onunhandledrejection={(e) => report(e.reason)} />

{#if app.ready}
  <div class="app">
    <div><Header /><MessagesHere /><FeatureOffer />
      {#if app.status.example}
        <div class="practice" role="status"><b>{t("menu.example")}</b><span>{t("practice.example")}</span></div>
      {:else if app.status.practising}
        <div class="practice" role="status"><b>{t("practice.title")}</b><span>{t("practice.banner")}</span><button onclick={() => app.practise(false)}>{t("practice.end")}</button></div>
      {/if}
    </div>
    {#if app.service}<main><Service /></main>{:else}
    <main class={{ told: app.locked && !open }}>
      {#if app.locked && !open}
        <div class="locked" role="status"><span>{t("lock.banner")}</span><button onclick={() => (app.askingLock = true)}>{t("lock.unlock")}</button></div>
      {/if}
      <!-- Switches all the screen's controls off together; it can still be read and scrolled. Live and Building
           hide their editing instead, and Monitor's checks stay in use. -->
      <fieldset disabled={app.locked && !open && app.tab !== "Monitor"}><Screen /></fieldset>
    </main>
    {/if}
  </div>
  <ReadyNotice />
  {#if app.settings}<SettingsDialog onclose={() => (app.settings = false)} />{/if}
  {#if app.askingService}<ServiceDialog />{/if}
  <div class="said" role="status">{#if app.said}<span>{app.said}</span>{/if}</div>
  <Splash />
{:else if failure}
  <div class="startup" role="alert">
    <img src="/favicon.png" alt="" width="48" height="48" />
    <h1>{t("page.couldNotStart")}</h1>
    <p>{t("page.lightsKeepLook")}</p>
    <p class="reason">{failure}</p>
    <button type="button" onclick={() => location.reload()}>{t("page.tryAgain")}</button>
  </div>
{:else}
  <div class="startup" role="status">
    <img src="/favicon.png" alt="" width="48" height="48" />
    <p>{t("page.starting")}</p>
  </div>
{/if}

<style>
  .app { display: grid; grid-template-rows: auto 1fr; height: 100vh; }
  /* The top bar keeps to the window's width: the show's name and the output status give way first (longer words in
     some languages, or an update waiting), so that Blackout and Panic always stay in view. */
  .app > div:first-child { min-width: 0; }
  main { min-height: 0; padding: 14px; display: grid; }
  main.told { grid-template-rows: auto minmax(0, 1fr); gap: 12px; }
  fieldset { display: contents; }
  .said { position: fixed; left: 0; right: 0; bottom: 18px; z-index: 30; display: grid; place-items: center; pointer-events: none; }
  .said span { max-width: min(560px, 90vw); padding: 9px 16px; border: 1px solid #4a505b; border-radius: 9px; background: #2b2f37; color: #f1f2f4; box-shadow: 0 6px 24px #0009; }
  .locked { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border: 1px solid var(--accent); border-radius: 8px; }
  .locked span { flex: 1; }
  /* Across the whole window on every screen: nobody may start a service without seeing it. */
  .practice { display: flex; align-items: center; gap: 14px; padding: 10px 16px; background: repeating-linear-gradient(135deg, #ffb84d 0 22px, #f5a93a 22px 44px); color: #1b1300; }
  .practice b { font-size: 1.15em; white-space: nowrap; }
  .practice span { flex: 1; }
  .practice button { background: #1b1300; color: #ffd796; border-color: #1b1300; white-space: nowrap; }
  .startup {
    box-sizing: border-box;
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 32px;
    background: #111317;
    color: #d6d8dc;
    text-align: center;
  }
  .startup img { object-fit: contain; }
  .startup h1, .startup p { margin: 0; }
  .startup h1 { font-size: 1.2rem; font-weight: 600; }
  .startup p { line-height: 1.5; }
  .startup .reason { max-width: 42rem; color: #9b9fa7; font-size: 0.85rem; overflow-wrap: anywhere; }
  .startup button {
    margin-top: 8px;
    padding: 10px 18px;
    border: 1px solid #ffb84d;
    border-radius: 6px;
    background: #23262c;
    color: #ffb84d;
    font: inherit;
    cursor: pointer;
  }
  .startup button:focus-visible { outline: 2px solid #ffb84d; outline-offset: 3px; }
</style>
