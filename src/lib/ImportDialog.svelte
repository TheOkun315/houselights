<script lang="ts">
  import { onMount } from "svelte";
  import type { PatchImport, Profile } from "./api";
  import { app, guessShape, keepProfile, newId, spot } from "./app.svelte";
  import DevicePicker from "./DevicePicker.svelte";
  import Modal from "./Modal.svelte";
  import { message, pieces, t, tn } from "./i18n.svelte";

  let { source, found, onclose }: { source: string; found: PatchImport; onclose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let chosen = $state.raw<(Profile | undefined)[]>(found.kinds.map(() => undefined));
  let picking = $state<number>();
  let positions = $state(true);
  // Unticked, only the stage places are used: they move lights already in this show, matched by universe and address.
  let lights = $state(true);

  onMount(async () => {
    chosen = await Promise.all(found.kinds.map((k) => (k.suggestion ? app.anyProfile(k.suggestion) : undefined)));
  });

  const placed = $derived(found.lights.filter((l) => l.position));
  const overflow = $derived(found.lights.filter((l) => chosen[l.kind] && l.address + chosen[l.kind]!.channels.length - 1 > 512));
  const ready = $derived(found.lights.filter((l) => chosen[l.kind] && !overflow.includes(l)));
  const kinds = $derived(found.kinds.map((k, i) => ({ ...k, i, count: found.lights.filter((l) => l.kind === i).length })));

  // Lights already in this show at the same universe and address, with the place the file gives them.
  const moves = $derived(found.lights.flatMap((light) => {
    if (!light.position) return [];
    const there = app.show.fixtures.find((f) => (f.universe ?? 1) === light.universe && f.address === light.address);
    return there ? [{ id: there.id, x: light.position[0], y: light.position[1] }] : [];
  }));

  async function move() {
    const done = await app.edit((s) => {
      for (const m of moves) {
        const fixture = s.fixtures.find((f) => f.id === m.id);
        if (fixture) Object.assign(fixture, { x: m.x, y: m.y });
      }
    });
    if (done) onclose();
  }

  async function add() {
    if (!lights) return move();
    const taken = app.show.fixtures.length;
    const done = await app.edit((s) => {
      ready.forEach((light, n) => {
        const profile = chosen[light.kind]!;
        keepProfile(s, profile);
        const place = positions && light.position ? { x: light.position[0], y: light.position[1] } : spot(taken + n);
        const followsMaster = profile.channels[0].role !== "switch";
        s.fixtures.push({ id: newId(light.name), name: light.name, description: "", profile: profile.id, address: light.address, ...(light.universe > 1 ? { universe: light.universe } : {}), ...place, followsMaster, house: false, shape: guessShape(profile.name), upright: false });
      });
    });
    if (done) onclose();
  }
</script>

<Modal title={t("import.title")} width={720}
  submit={lights ? tn("import.addLights", ready.length) : tn("import.moveLights", moves.length)}
  disabled={lights ? !ready.length : !moves.length} {onclose} onsubmit={add}>
  <p>{t("import.summary", { source: message(source), lights: tn("import.lights", found.lights.length), kinds: tn("import.kinds", found.kinds.length) })}</p>
  <div class="choices">
    <label class="row"><input type="checkbox" bind:checked={lights} /> <span>{#each pieces("import.lightsOption") as p}{#if p.slot === "label"}<b>{t("import.lightsLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {#if placed.length}
      <label class="row"><input type="checkbox" bind:checked={positions} disabled={!lights} /> <span>{#each pieces(lights ? "import.placesOption" : "import.placesOptionMove", { places: tn("import.places", placed.length), lights: tn("import.lights", moves.length) }) as p}{#if p.slot === "label"}<b>{t("import.placesLabel")}</b>{:else}{p.text}{/if}{/each}</span></label>
    {/if}
  </div>
  {#if !lights && !placed.length}<p class="warn small">{t("import.noPlaces")}</p>{/if}
  {#if lights}
  <p class="muted">{t("import.checkKinds")}</p>
  <ul>
    {#each kinds as k (k.i)}
      {const type = $derived(chosen[k.i])}
      <li>
        <span class="count">{k.count} ×</span>
        <span class="grow">{k.manufacturer} {k.model}<small>{k.mode}</small></span>
        <button type="button" class={["pick", { missing: !type }]} onclick={() => (picking = k.i)}>{type ? t("import.typeChannels", { name: type.name, count: type.channels.length }) : t("import.chooseDevice")}</button>
        <button type="button" class="quiet" disabled={!type} onclick={() => (chosen = chosen.with(k.i, undefined))}>{t("import.leaveOut")}</button>
      </li>
    {/each}
  </ul>
  {/if}
  {#if placed.length && (positions || !lights)}
    <svg class="plan" viewBox="0 0 600 180" role="img" aria-label={t("import.planLabel")}>
      {#each placed as light, i (i)}
        <g transform="translate({light.position![0] * 600}, {light.position![1] * 180})">
          <title>{t("import.lightTitle", { name: light.name, universe: light.universe, address: light.address })}</title>
          <circle r="5" /><text y="-10" text-anchor="middle">{light.name}</text>
        </g>
      {/each}
    </svg>
    {#if placed.length < found.lights.length}<p class="muted small">{t("import.withoutPlace")}</p>{/if}
  {/if}
  <details><summary>{t("import.review")}</summary>
    <div class="patches"><table><thead><tr><th>{t("import.colLight")}</th><th>{t("import.colUniverse")}</th><th>{t("import.colAddress")}</th><th>{t("import.colPlace")}</th></tr></thead>
      <tbody>{#each found.lights as light, i (i)}<tr><td>{light.name}</td><td>{light.universe}</td><td>{light.address}</td><td>{light.position ? t("import.found") : t("import.notInFile")}</td></tr>{/each}</tbody>
    </table></div>
  </details>
  {#if overflow.length}<p class="muted small">{t("import.overflow", { names: overflow.map((l) => l.name).join(", ") })}</p>{/if}
  {#if found.skipped.length}
    <details><summary>{tn("import.skipped", found.skipped.length)}</summary>{#each found.skipped as line, i (i)}<p class="muted small">{message(line)}</p>{/each}</details>
  {/if}
  <p class="muted small">{t(lights ? "import.footAdd" : "import.footMove")}</p>
</Modal>

{#if picking !== undefined}
  {const index = $derived(picking)}
  <DevicePicker query={found.kinds[index].model} chosen={chosen[index]?.id} onclose={() => (picking = undefined)}
    onpick={(p) => { chosen = chosen.with(index, p); picking = undefined; }} />
{/if}

<style>
  .plan { display: block; width: 100%; max-height: 180px; margin: 12px 0; background: var(--bg, #111317); border: 1px solid var(--line); border-radius: 8px; }
  .plan circle { fill: var(--accent); }
  .plan text { fill: var(--muted); font-size: 11px; }
  .patches { max-height: 180px; overflow: auto; }
  table { width: 100%; border-collapse: collapse; }
  th, td { text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--line); }

  ul { list-style: none; margin: 0; padding: 0; max-height: 44vh; overflow: auto; }
  li { display: flex; align-items: center; gap: 10px; padding: 8px 2px; border-top: 1px solid var(--line); }
  .count { min-width: 34px; color: var(--muted); }
  small { display: block; color: var(--muted); }
  .pick { max-width: 280px; }
  .missing { border-color: var(--accent); }
  .choices { display: grid; gap: 6px; margin: 8px 0 12px; }
  .choices label { display: flex; gap: 10px; align-items: flex-start; }
  .warn { color: var(--accent); }
</style>
