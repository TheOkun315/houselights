<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./api";
  import type { OutputSelection, Port } from "./api";
  import { app } from "./app.svelte";
  import { message, t } from "./i18n.svelte";

  const KINDS = ["pro", "openDmx", "artNet", "sacn"] as const;
  type Kind = (typeof KINDS)[number];
  const kindOf = (s: OutputSelection): Kind => (s.mode === "auto" || s.mode === "port" ? "pro" : s.mode);

  const multipleUniverses = $derived(app.show.fixtures.some(f => (f.universe ?? 1) > 1));
  const selection = $derived(app.status.output.selection);
  const connection = $derived(app.status.output.connection);
  const output = $derived(app.status.output);
  let ports = $state<Port[]>([]);
  /** Picked here. Not in use yet while something still has to be filled in. */
  let draft = $state<Kind>();
  const kind = $derived(draft ?? kindOf(selection));
  const inUse = $derived(kind === kindOf(selection));
  let address = $state("");
  let universe = $state<number | null>(null);

  const path = $derived("path" in selection && inUse ? selection.path : "");
  const known = $derived(ports.filter((p) => p.recognised));
  const others = $derived(ports.filter((p) => !p.recognised));
  const cables = $derived(ports.filter((p) => p.maybeOpenDmx));
  const least = $derived(kind === "sacn" ? 1 : 0);
  const most = $derived(kind === "sacn" ? 63999 : 32767);

  const summary = $derived.by(() => {
    const c = connection;
    if (!inUse) return kind === "openDmx" ? t("output.chooseCable") : t("output.fillIn");
    if (c.state === "searching") return t("output.searching");
    if (c.state === "failed") return t("output.retrying", { reason: message(c.reason) });
    const idle = output.framesSent > 0 && output.rate <= 0;
    if (kind === "artNet" || kind === "sacn")
      return t(idle ? "output.networkSummaryIdle" : "output.networkSummary", { name: c.name, path: c.path });
    return c.name === c.path ? t(idle ? "output.connectedToIdle" : "output.connectedTo", { path: c.path }) : t(idle ? "output.namedIdle" : "output.named", { name: c.name, path: c.path });
  });

  const refresh = () => app.attempt(async () => (ports = await api.listPorts()));
  onMount(() => {
    refresh();
    fill();
  });

  /** Shows what is in use, or the usual start for this kind. */
  function fill() {
    const current = inUse && "universe" in selection ? selection : undefined;
    address = current?.address ?? "";
    universe = current?.universe ?? least;
  }

  const use = (next: OutputSelection) => app.attempt(() => api.selectOutput(next));

  function change(next: Kind) {
    draft = next;
    fill();
    if (next === kindOf(selection)) draft = undefined;
    else if (next === "pro") use({ mode: "auto" });
  }

  function useNetwork(e: SubmitEvent) {
    e.preventDefault();
    const typed = address.trim();
    const valid = /^(\d{1,3})(\.\d{1,3}){3}$/.test(typed) && typed.split(".").every((n) => Number(n) < 256);
    if (typed ? !valid : kind === "artNet") return (app.problem = t("output.addressProblemLong"));
    if (kind === "artNet") use({ mode: "artNet", address: typed, universe: universe ?? least });
    else use({ mode: "sacn", address: typed || null, universe: universe ?? least });
  }

  const mirror = $derived(app.status.output.mirror);
  let mirrorKind = $state<"off" | "artNet" | "sacn">("off");
  let mirrorAddress = $state("");
  let mirrorUniverse = $state<number | null>(0);
  onMount(() => {
    mirrorKind = mirror?.selection.mode ?? "off";
    mirrorAddress = mirror?.selection.address ?? "";
    mirrorUniverse = mirror?.selection.universe ?? 0;
  });
  function changeMirror(next: "off" | "artNet" | "sacn") {
    mirrorKind = next;
    const current = mirror?.selection.mode === next ? mirror.selection : undefined;
    mirrorAddress = current?.address ?? "";
    mirrorUniverse = current?.universe ?? (next === "sacn" ? 1 : 0);
    if (next === "off") app.attempt(() => api.selectMirror(null));
  }
  function useMirror(e: SubmitEvent) {
    e.preventDefault();
    const address = mirrorAddress.trim();
    const valid = /^(\d{1,3})(\.\d{1,3}){3}$/.test(address) && address.split(".").every((n) => Number(n) < 256);
    if (address ? !valid : mirrorKind === "artNet") {
      app.problem = t("output.addressProblem");
      return;
    }
    if (mirrorUniverse === null || !Number.isInteger(mirrorUniverse)) return;
    if (mirrorKind === "artNet") app.attempt(() => api.selectMirror({ mode: "artNet", address, universe: mirrorUniverse! }));
    if (mirrorKind === "sacn") app.attempt(() => api.selectMirror({ mode: "sacn", address: address || null, universe: mirrorUniverse! }));
  }
  const mirrorSummary = $derived.by(() => {
    if (!mirror) return t("output.mirrorOff");
    const c = mirror.connection;
    if (c.state === "failed") return t("output.mirrorRetrying", { reason: message(c.reason) });
    if (c.state === "searching") return t("output.mirrorConnecting");
    return t("output.mirrorSummary", { name: c.name, path: c.path, sent: mirror.framesSent === 0 ? t("output.nothingSent") : multipleUniverses ? t("output.sendingPatched") : t("output.sendingSame") });
  });
</script>

{#if multipleUniverses}<p class="muted">{t("output.universeHelp")}</p>{/if}
<div class="output-row">
<label class="field"><span>{t("output.interface")}</span>
  <select class="kind" value={kind} onchange={(e) => change(e.currentTarget.value as Kind)}>
    {#each KINDS as id (id)}<option value={id}>{t(`output.kind.${id}`)}</option>{/each}
  </select>
</label>
{#if kind === "pro"}
  <label class="field"><span>{t("output.whichOne")}</span>
    <select value={path} onfocus={refresh} onchange={(e) => use(e.currentTarget.value ? { mode: "port", path: e.currentTarget.value } : { mode: "auto" })}>
      <option value="">{t("output.automatic")}</option>
      {#each known as p (p.path)}<option value={p.path}>{p.name}</option>{/each}
      {#if path && !ports.some((p) => p.path === path)}<option value={path}>{path}</option>{/if}
      {#if others.length}
        <optgroup label={t("output.notRecognised")}>{#each others as p (p.path)}<option value={p.path}>{p.name} ({p.path})</option>{/each}</optgroup>
      {/if}
    </select>
  </label>
{:else if kind === "openDmx"}
  <label class="field"><span>{t("output.whichOne")}</span>
    <select value={path} onfocus={refresh} onchange={(e) => use({ mode: "openDmx", path: e.currentTarget.value })}>
      <option value="" disabled>{cables.length ? t("output.choose") : t("output.noCable")}</option>
      {#each cables as p (p.path)}<option value={p.path}>{p.name} ({p.path.replace("/dev/cu.", "")})</option>{/each}
      {#if path && !cables.some((p) => p.path === path)}<option value={path}>{path}</option>{/if}
    </select>
  </label>
{:else}
  <form onsubmit={useNetwork}>
    <label class="field"><span>{t("output.boxAddress")}</span><input class="address" bind:value={address} placeholder={kind === "sacn" ? t("output.multicast") : "192.168.1.50"} /></label>
    <label class="field"><span>{multipleUniverses ? t("output.firstUniverse") : t("output.universe")}</span><input class="universe" type="number" min={least} max={most} required bind:value={universe} /></label>
    <button>{t("output.use")}</button>
  </form>
{/if}
<p class="grow muted">{summary}</p>
</div>
<div class="output-row">
  <label class="field"><span>{t("output.alsoSendTo")}</span>
    <select value={mirrorKind} onchange={(e) => changeMirror(e.currentTarget.value as typeof mirrorKind)}>
      <option value="off">{t("output.off")}</option><option value="artNet">{t("output.kind.artNet")}</option><option value="sacn">{t("output.kind.sacn")}</option>
    </select>
  </label>
  {#if mirrorKind !== "off"}
    <form onsubmit={useMirror}>
      <label class="field"><span>{t("output.boxAddress")}</span><input class="address" bind:value={mirrorAddress} placeholder={mirrorKind === "sacn" ? t("output.multicast") : "192.168.1.50"} /></label>
      <label class="field"><span>{multipleUniverses ? t("output.firstUniverse") : t("output.universe")}</span><input class="universe" type="number" min={mirrorKind === "sacn" ? 1 : 0} max={mirrorKind === "sacn" ? 63999 : 32767} required bind:value={mirrorUniverse} /></label>
      <button>{t("output.use")}</button>
    </form>
  {/if}
  <p class="grow muted">{mirrorKind !== "off" && mirrorKind !== mirror?.selection.mode ? t("output.fillIn") : mirrorSummary}</p>
</div>

<style>
  .output-row { display: flex; flex-wrap: wrap; align-items: end; gap: 10px; width: 100%; }
  select { width: 200px; }
  .kind { width: 190px; }
  form { display: flex; gap: 10px; align-items: end; }
  .address { width: 140px; }
  .universe { width: 76px; }
  p { min-width: 160px; flex-basis: 0; }
</style>
