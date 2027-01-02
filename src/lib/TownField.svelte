<script lang="ts">
  // Where the building is: a town is searched by name, state or country, in a list inside the app. Coordinates copied from a map work too.
  // Only what is picked counts: a name half typed goes back to the saved one when the field is left.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { locale, t } from "./i18n.svelte";
  import { plain, readPlace } from "./place";

  let { id, value, save }: {
    id: string;
    /** What is saved, as it is shown. */
    value: string;
    /** In degrees. Resolves to true once it is kept. */
    save: (north: number, east: number, name: string) => Promise<boolean>;
  } = $props();

  let typed = $state<string>();
  let found = $state.raw<api.Town[]>([]);
  let at = $state(0);
  /** What `found` is the answer to. */
  let asked = $state("");
  let wait: ReturnType<typeof setTimeout> | undefined;
  const text = $derived(plain(typed ?? ""));

  const country = (code: string) => {
    try {
      return new Intl.DisplayNames(locale(), { type: "region" }).of(code) ?? code;
    } catch {
      return code;
    }
  };
  const around = (town: api.Town) => [town.region === town.name ? "" : town.region, country(town.country)].filter(Boolean).join(", ");

  async function look() {
    clearTimeout(wait);
    const of = text;
    if (of === asked) return;
    const towns = of.length > 1 && !readPlace(typed ?? "") ? ((await app.attempt(() => api.findTown(of))) ?? []) : [];
    // Typed on meanwhile: that has its own answer coming.
    if (of === text) [found, at, asked] = [towns, 0, of];
  }
  function type(now: string) {
    typed = now;
    clearTimeout(wait);
    wait = setTimeout(look, 150);
  }
  function done() {
    clearTimeout(wait);
    [typed, found, asked] = [undefined, [], ""];
  }
  const pick = async (town: api.Town) => {
    if (await save(town.north / 100, town.east / 100, `${town.name}, ${around(town)}`)) done();
  };
  async function enter() {
    const place = readPlace(typed ?? "");
    if (place) return void ((await save(...place, "")) && done());
    await look();
    if (found[at]) await pick(found[at]);
  }
  function press(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (found.length) at = (at + (e.key === "ArrowDown" ? 1 : found.length - 1)) % found.length;
    } else if (e.key === "Enter") void enter();
    else if (e.key === "Escape" && typed !== undefined) done();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  /** Coordinates need no picking, so they are kept when the field is left. */
  const leave = () => (readPlace(typed ?? "") ? void enter() : done());
  $effect(() => () => clearTimeout(wait));
</script>

<div class="town">
  <input {id} type="text" autocomplete="off" spellcheck="false" maxlength="80" role="combobox" aria-autocomplete="list" aria-expanded={!!found.length} aria-controls="{id}-found"
    aria-activedescendant={found[at] ? `${id}-${at}` : undefined} placeholder={t("rooms.townHint")} value={typed ?? value}
    onfocus={(e) => e.currentTarget.select()} oninput={(e) => type(e.currentTarget.value)} onkeydown={press} onblur={leave} />
  <!-- Pressed with the mouse, a town is picked before the field is left. -->
  <div id="{id}-found" role="listbox" tabindex="-1" aria-label={t("rooms.place")} class={{ some: found.length }} onpointerdown={(e) => e.preventDefault()} onmousedown={(e) => e.preventDefault()}>
    {#each found as town, i (i)}
      <button type="button" id="{id}-{i}" role="option" tabindex="-1" aria-selected={i === at} class={{ at: i === at }} onclick={() => pick(town)}><b>{town.name}</b> <small>{around(town)}</small></button>
    {/each}
  </div>
  {#if asked.length > 1 && asked === text && !found.length && !readPlace(typed ?? "")}<p class="warn" role="alert">{t("rooms.noTown")}</p>{/if}
</div>

<style>
  .town { flex: 1; min-width: 240px; display: grid; gap: 4px; }
  input { width: 100%; }
  [role="listbox"].some { display: grid; gap: 2px; padding: 4px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  [role="listbox"] button { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 8px; padding: 7px 10px; border: 1px solid transparent; background: none; text-align: left; }
  [role="listbox"] button:hover { background: var(--raised); }
  [role="listbox"] button.at { border-color: var(--accent); background: var(--raised); }
  small { color: var(--muted); font-size: var(--fs-small); }
  p { margin: 0; font-size: var(--fs-small); }
  .warn { color: var(--accent); }
</style>
