<script lang="ts">
  // Lights that Home Assistant already switches, in the same rooms as the hubs' own. The access token goes to the engine and never comes back.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import Fold from "./Fold.svelte";
  import { t } from "./i18n.svelte";

  const building = $derived(app.status.building);
  const ha = $derived(building?.homeAssistant);
  const status = $derived(ha?.status ?? "notConfigured");
  const SAYS = { connecting: "ha.connecting", connected: "ha.connected", notReached: "ha.notReached", signInRefused: "ha.refused", invalidReply: "ha.unreadable", privateFileError: "ha.notSaved" } as const;

  let { open: unfolded = $bindable(false), onchoose }: { open?: boolean; onchoose?: (open: boolean) => void } = $props();

  let open = $state<"no" | "connect" | "choose" | "disconnect">("no");
  let address = $state("");
  let token = $state("");
  let there = $state<api.HaLight[]>([]);
  let find = $state("");
  let copied = $state(false);
  // Lights of a hub on Wi-Fi: those Home Assistant can have too (hub/home-assistant).
  const hubs = $derived((building?.hubs.some((h) => h.wifi?.address) || !!building?.away.length) && !!building?.lights.some((l) => !l.id.startsWith("ha:")));
  let chosen = $state<string[]>([]);
  const known = $derived(new Set(building?.lights.map((l) => l.id)));
  const shown = $derived(there.filter((l) => !known.has(l.id) && `${l.name} ${l.id}`.toLowerCase().includes(find.trim().toLowerCase())));

  function connecting() {
    address = ha?.address || "http://homeassistant.local:8123";
    token = "";
    open = "connect";
  }
  const connect = () =>
    app.attempt(async () => {
      await api.haConnect(address.trim(), token.trim());
      token = "";
      open = "no";
    });
  const choose = () =>
    app.attempt(async () => {
      there = await api.haLights();
      [chosen, find, open] = [[], "", "choose"];
    });
  const add = () =>
    app.attempt(async () => {
      await api.haAdd($state.snapshot(chosen));
      open = "no";
    });
  const copy = () =>
    app.attempt(async () => {
      await api.haCopyCode();
      copied = true;
    });
  const disconnect = () =>
    app.attempt(async () => {
      await api.haDisconnect();
      open = "no";
    });
</script>

<Fold title="Home Assistant" bind:open={unfolded} {onchoose}>
{#snippet beside()}
  {#if status !== "notConfigured"}<span class={{ small: true, muted: status === "connected" || status === "connecting", warn: status !== "connected" && status !== "connecting" }}>{t(SAYS[status])}</span>{/if}
{/snippet}
{#if status === "notConfigured" && open !== "connect"}
  <div class="row">
    <p class="muted small grow">{t("ha.intro")}</p>
    <button type="button" class="quiet" onclick={connecting}>{t("ha.open")}</button>
  </div>
{:else if open === "connect"}
  <p class="muted small">{t("ha.tokenHint")}</p>
  <div class="row">
    <input class="grow" aria-label={t("ha.address")} placeholder={t("ha.address")} bind:value={address} autocomplete="off" spellcheck="false" />
    <input class="grow" type="password" aria-label={t("ha.token")} placeholder={t("ha.token")} bind:value={token} autocomplete="off" />
    <button type="button" class="primary" disabled={!address.trim() || !token.trim()} onclick={connect}>{t("ha.connect")}</button>
    <button type="button" class="quiet" onclick={() => { open = "no"; token = ""; }}>{t("modal.cancel")}</button>
  </div>
{:else if status !== "notConfigured"}
  <div class="row">
    <span class={{ small: true, grow: true, muted: status === "connected" || status === "connecting", warn: status !== "connected" && status !== "connecting" }} role="status">{t(SAYS[status])}{ha?.address ? ` · ${ha.address.replace(/\/$/, "")}` : ""}</span>
    {#if open === "no"}
      <button type="button" class="primary" disabled={status !== "connected"} onclick={choose}>{t("ha.choose")}</button>
      <button type="button" class="quiet" onclick={connecting}>{t("ha.change")}</button>
      <button type="button" class="quiet" onclick={() => (open = "disconnect")}>{t("ha.disconnect")}</button>
    {/if}
  </div>
  {#if open === "disconnect"}
    <div class="row">
      <span class="small grow">{t("ha.disconnectSure")}</span>
      <button type="button" class="primary" onclick={disconnect}>{t("ha.disconnect")}</button>
      <button type="button" class="quiet" onclick={() => (open = "no")}>{t("modal.cancel")}</button>
    </div>
  {:else if open === "choose"}
    <input aria-label={t("ha.find")} placeholder={t("ha.find")} bind:value={find} autocomplete="off" />
    <div class="there">
      {#each shown as l (l.id)}
        <label><input type="checkbox" value={l.id} bind:group={chosen} /> <span>{l.name}</span> <span class="muted small">{l.id.slice(3)}</span></label>
      {:else}<p class="muted small">{t("ha.none")}</p>{/each}
    </div>
    <div class="row">
      <button type="button" class="primary" disabled={!chosen.length} onclick={add}>{t("ha.add", { count: chosen.length })}</button>
      <button type="button" class="quiet" onclick={() => (open = "no")}>{t("modal.cancel")}</button>
    </div>
  {/if}
{/if}
{#if hubs}
  <div class="row">
    <p class="muted small grow">{t("ha.other")}</p>
    <button type="button" class="quiet" onclick={copy}>{t("ha.copy")}</button>
  </div>
  {#if copied}
    <p class="small" role="status">{t("ha.copied")}</p>
    <p class="muted small">{t("ha.first", { where: "github.com/TheOkun315/lightusher/tree/main/hub/home-assistant" })}</p>
  {/if}
{/if}
</Fold>

<style>
  p { margin: 0; }
  .warn { color: var(--accent); }
  .there { display: grid; gap: 6px; max-height: 260px; overflow: auto; }
  .there label { display: flex; gap: 8px; align-items: baseline; }
  .there input { align-self: center; }
</style>
