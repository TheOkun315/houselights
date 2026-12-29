<script lang="ts">
  // The presets on Stage, grouped by their colour (Lightkey's folders came over as colours), each on a tidy row with
  // the colours it holds and what kind of values. Click a row to put it on its lights; right-click it (or its ⋯) for
  // Edit, Rename, Duplicate, Update from the selected lights and Delete.
  import type { Preset } from "./api";
  import * as api from "./api";
  import { app, newId } from "./app.svelte";
  import { t, tn } from "./i18n.svelte";
  import { lightOf } from "./looks";

  let { onuse }: { onuse: (preset: Preset) => void } = $props();

  let search = $state("");
  let closed = $state<Record<string, boolean>>({});
  /** The open right-click menu: which preset, and where. */
  let menu = $state<{ id: string; x: number; y: number } | null>(null);
  let renaming = $state("");
  let deleting = $state("");

  const presets = $derived(app.show.presets.filter((p) => !search.trim() || p.name.toLowerCase().includes(search.trim().toLowerCase())));
  /** Groups by colour, in the order they first appear. */
  const groups = $derived.by(() => {
    const out: { color: string; list: Preset[] }[] = [];
    for (const p of presets) {
      const group = out.find((g) => g.color.toLowerCase() === p.color.toLowerCase());
      if (group) group.list.push(p);
      else out.push({ color: p.color, list: [p] });
    }
    return out;
  });
  const usedBy = (id: string) => app.show.scenes.filter((s) => s.presets.includes(id));

  /** The colours a preset puts on its lights, for the strip on its row (at most five). */
  function strip(p: Preset) {
    const seen = new Map<string, number>();
    for (const [id, values] of Object.entries(p.look)) {
      const fixture = app.show.fixtures.find((f) => f.id === id);
      const light = fixture && lightOf(fixture.profile, values);
      if (light) seen.set(light.color, (seen.get(light.color) ?? 0) + light.level);
    }
    return [...seen.entries()].sort((a, b) => b[1] - a[1]).slice(0, 5).map(([color, weight]) => ({ color, weight }));
  }

  function open(e: MouseEvent, p: Preset) {
    e.preventDefault();
    deleting = "";
    // Pressed with the keyboard there is no pointer: under the button then.
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const [x, y] = e.detail || e.type === "contextmenu" ? [e.clientX, e.clientY] : [box.left, box.bottom];
    opener = e.currentTarget as HTMLElement;
    menu = { id: p.id, x: Math.min(x, window.innerWidth - 220), y: Math.min(y, window.innerHeight - 260) };
  }
  let opener: HTMLElement | undefined;
  /** The keyboard goes into the menu, and back to where it was unless something else took it. */
  function focusMenu(el: HTMLElement) {
    el.querySelector<HTMLElement>("[role=menuitem]")?.focus({ focusVisible: false } as FocusOptions);
    return () => setTimeout(() => { if (document.activeElement === document.body && opener?.isConnected) opener.focus({ focusVisible: false } as FocusOptions); });
  }
  const close = () => (menu = null);

  function rename(id: string, name: string) {
    renaming = "";
    if (!name.trim()) return;
    app.edit((s) => {
      const p = s.presets.find((x) => x.id === id);
      if (p) p.name = name.trim();
    });
  }

  function duplicate(p: Preset) {
    const copyName = t("presetList.copyName", { name: p.name });
    const copy = { ...$state.snapshot(p), id: newId(copyName), name: copyName };
    app.edit((s) => s.presets.splice(s.presets.findIndex((x) => x.id === p.id) + 1, 0, copy));
    renaming = copy.id;
  }

  async function updateFromSelected(p: Preset) {
    const fixtures = [...new Set([...Object.keys(p.look), ...app.selected])];
    await app.load(() => api.recordPreset({ id: p.id, name: p.name, color: p.color, fixtures, parts: app.partsOf(p.look) }, app.aside));
  }

  function remove(id: string) {
    deleting = "";
    if (app.editingPreset === id) app.editingPreset = null;
    app.edit((s) => {
      s.presets = s.presets.filter((p) => p.id !== id);
      for (const scene of s.scenes) scene.presets = scene.presets.filter((x) => x !== id);
    });
  }
</script>

<svelte:window onclick={close} onkeydown={(e) => e.key === "Escape" && (close(), (renaming = ""))} />

{#if app.show.presets.length > 8}
  <input class="search" type="search" placeholder={t("presetList.find")} aria-label={t("presetList.find")} bind:value={search} />
{/if}

<div class="groups">
  {#each groups as g (g.color)}
    {const shut = $derived(closed[g.color] && !search)}
    <div class="group" style:--color={g.color}>
      <button class="group-head" aria-expanded={!shut} onclick={() => (closed[g.color] = !closed[g.color])}>
        <i class="swatch"></i>
        <span class="grow">{tn("presetList.presets", g.list.length)}</span>
        <span class="chevron">{shut ? "▸" : "▾"}</span>
      </button>
      {#if !shut}
        {#each g.list as p (p.id)}
          {const parts = $derived(app.partsOf(p.look))}
          {const lights = $derived(Object.keys(p.look).length)}
          <div class={["preset", { editing: app.editingPreset === p.id }]} role="listitem" oncontextmenu={(e) => open(e, p)}>
            {#if renaming === p.id}
              <!-- svelte-ignore a11y_autofocus (renaming was just asked for) -->
              <input class="rename" value={p.name} aria-label={t("presetList.newName", { name: p.name })} autofocus
                onblur={(e) => rename(p.id, e.currentTarget.value)}
                onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
            {:else}
              <button class="use" title={t("presetList.useTitle", { name: p.name })} onclick={() => onuse(p)}>
                <span class="strip" aria-hidden="true">
                  {#each strip(p) as c (c.color)}<i style:background={c.color} style:flex-grow={c.weight}></i>{:else}<i class="dark"></i>{/each}
                </span>
                <span class="name">{p.name}{#if usedBy(p.id).length}<small>{t("presetList.usedIn", { scenes: usedBy(p.id).map((s) => s.name).join(", ") })}</small>{/if}</span>
                <span class="meta" title={tn("presetList.lightsAndParts", lights, { parts: parts.map((x) => t(`parts.${x}`).toLowerCase()).join(", ") })}>{lights}</span>
              </button>
              <button class="more quiet" aria-label={t("presetList.more", { name: p.name })} onclick={(e) => { e.stopPropagation(); open(e, p); }}>⋯</button>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  {:else}
    <p class="muted small">{t("presetList.noMatch", { search })}</p>
  {/each}
</div>

{#if menu}
  {const p = $derived(app.show.presets.find((x) => x.id === menu?.id))}
  {#if p}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape closes it) -->
    <div class="menu" {@attach focusMenu} role="menu" tabindex="-1" style:left="{menu.x}px" style:top="{menu.y}px" onclick={(e) => e.stopPropagation()}>
      <div class="menu-title">{p.name}</div>
      <button role="menuitem" onclick={() => (onuse(p), close())}>{t("presetList.putOn")}</button>
      <button role="menuitem" onclick={() => ((app.editingPreset = p.id), close())}>{t("presetList.edit")}</button>
      <button role="menuitem" onclick={() => ((renaming = p.id), close())}>{t("presetList.rename")}</button>
      <button role="menuitem" onclick={() => (duplicate(p), close())}>{t("presetList.duplicate")}</button>
      <button role="menuitem" disabled={!app.selected.length} title={app.selected.length ? "" : t("presetList.selectFirst")}
        onclick={() => (updateFromSelected(p), close())}>{t("presetList.update")}</button>
      <hr />
      {#if deleting === p.id}
        {const users = $derived(usedBy(p.id).length)}
        <button role="menuitem" class="danger" onclick={() => (remove(p.id), close())}>
          {users ? tn("presetList.deleteAndRemove", users) : t("presetList.yesDelete")}
        </button>
      {:else}
        <button role="menuitem" class="danger-text" onclick={() => (deleting = p.id)}>{t("presetList.deleteAsk")}</button>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .search { width: 100%; margin-bottom: 8px; }
  .groups { display: grid; gap: 6px; }
  .group { border-left: 3px solid var(--color); border-radius: 0 8px 8px 0; background: #ffffff05; }
  .group-head { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 26px; padding: 3px 8px; background: none; border: none; color: var(--muted); font-size: 12px; }
  .swatch { width: 10px; height: 10px; border-radius: 3px; background: var(--color); }
  .chevron { font-size: 11px; }
  .preset { display: flex; align-items: center; gap: 2px; padding: 0 4px 0 8px; }
  .preset.editing { background: color-mix(in srgb, var(--accent) 14%, transparent); border-radius: 6px; }
  .use { flex: 1; display: grid; grid-template-columns: 34px 1fr auto; align-items: center; gap: 8px; min-height: 30px; padding: 3px 6px; text-align: left; background: none; border-color: transparent; font-size: 13px; }
  .use:hover:not(:disabled) { background: var(--raised); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name small { display: block; overflow: hidden; text-overflow: ellipsis; color: var(--muted); font-size: 11px; line-height: 1.2; }
  .meta { color: var(--muted); font-size: 11px; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .strip { display: flex; gap: 1px; height: 8px; border-radius: 3px; overflow: hidden; background: #0007; }
  .strip i { flex-basis: 0; min-width: 3px; }
  .strip i.dark { flex-grow: 1; background: #ffffff10; }
  .more { min-height: 26px; padding: 0 8px; opacity: 0; }
  .preset:hover .more, .more:focus-visible { opacity: 1; }
  .rename { flex: 1; margin: 2px 0; }
  .menu { position: fixed; z-index: 50; min-width: 210px; padding: 6px; border-radius: 10px; background: var(--panel); border: 1px solid var(--line); box-shadow: 0 12px 32px #000a; display: grid; gap: 1px; }
  .menu-title { padding: 4px 10px 6px; font-size: 12px; color: var(--muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu button { text-align: left; background: none; border-color: transparent; min-height: 30px; padding: 4px 10px; font-size: 13px; }
  .menu button:hover:not(:disabled) { background: var(--raised); }
  .menu hr { border: none; border-top: 1px solid var(--line); margin: 4px 2px; width: auto; }
  .menu .danger-text { color: var(--bad); }
  .menu .danger { background: var(--bad); color: #1b0b0a; }
</style>
