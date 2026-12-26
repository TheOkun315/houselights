<script lang="ts">
  import { onMount } from "svelte";
  import type { Profile } from "./api";
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";

  let { onpick, chosen, query = "", focus = false }: { onpick: (profile: Profile) => void; chosen?: string; query?: string; focus?: boolean } = $props();

  type Row = { key: string; maker: string; name: string; modes: { id: string; name: string; channels: number }[] };
  const SHOWN = 60;

  // svelte-ignore state_referenced_locally
  let text = $state(query);
  onMount(() => void app.loadLibrary());

  const plain = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();
  const words = $derived(plain(text).split(" ").filter(Boolean));
  const matches = (hay: string) => {
    // Without spaces too, so that "slim par" finds "SlimPAR" and "prohusb" finds "Pro H USB".
    const tight = hay.replaceAll(" ", "");
    return words.every((w) => hay.includes(w) || tight.includes(w));
  };

  const row = (p: Profile): Row => ({ key: p.id, maker: p.manufacturer, name: p.name, modes: [{ id: p.id, name: "", channels: p.channels.length }] });
  const local = (list: Profile[]) => list.filter((p) => matches(plain(`${p.manufacturer} ${p.name}`))).map(row);
  const library = $derived(
    (app.library?.lights ?? []).map((l) => ({ hay: plain(`${l.manufacturer} ${l.name} ${l.shortName}`), row: { key: l.modes[0].id, maker: l.manufacturer, name: l.name, modes: l.modes } })),
  );
  const found = $derived(words.length ? library.filter((l) => matches(l.hay)).map((l) => l.row) : []);
  const sections = $derived.by(() => {
    // Kept on the id so that it works in every language.
    const sections: ["show" | "builtIn" | "library", Row[]][] = [
      ["show", local(app.show.profiles)],
      ["builtIn", local(app.generic)],
      ["library", found.slice(0, SHOWN)],
    ];
    return sections.filter(([, rows]) => rows.length);
  });

  /** Adds the number of channels, unless the name already gives it. */
  const modeLabel = (m: Row["modes"][number]) => (/\d\s*-?ch/i.test(m.name) ? m.name : t("deviceSearch.modeLabel", { name: m.name, count: m.channels }));

  async function pick(id: string) {
    const profile = await app.anyProfile(id);
    if (profile) onpick(profile);
  }
</script>

<div class="search">
  <!-- svelte-ignore a11y_autofocus -->
  <input type="search" autofocus={focus} aria-label={t("deviceSearch.label")} placeholder={app.library ? t("deviceSearch.placeholderCount", { count: app.library.lights.length }) : t("deviceSearch.placeholder")} bind:value={text} />
  <div class="scroll list">
    {#each sections as [id, rows] (id)}
      <h3>{t(`deviceSearch.section.${id}`)}</h3>
      {#each rows as r (r.key)}
        {#if r.modes.length === 1}
          <button type="button" aria-pressed={chosen === r.modes[0].id} class={["quiet", "single", { on: chosen === r.modes[0].id }]} onclick={() => pick(r.modes[0].id)}>
            <span>{r.name}{#if id === "library"}<small>{r.maker}</small>{/if}</span><small>{t("deviceSearch.channels", { count: r.modes[0].channels })}</small>
          </button>
        {:else}
          <div class="light">
            <span>{r.name}<small>{r.maker}</small></span>
            <div class="modes">
              {#each r.modes as m (m.id)}
                <button type="button" aria-pressed={chosen === m.id} class={{ on: chosen === m.id }} title={t("deviceSearch.modeTitle", { name: m.name, count: m.channels })} onclick={() => pick(m.id)}>{modeLabel(m)}</button>
              {/each}
            </div>
          </div>
        {/if}
      {/each}
    {/each}
    {#if found.length > SHOWN}<p class="muted small">{t("deviceSearch.more", { count: found.length - SHOWN })}</p>{/if}
    {#if !sections.length}
      <p class="muted">{t("deviceSearch.nothing")}</p>
      {#each app.generic as p (p.id)}
        <button type="button" class="quiet single" onclick={() => pick(p.id)}><span>{p.name}</span><small>{t("deviceSearch.channels", { count: p.channels.length })}</small></button>
      {/each}
    {/if}
  </div>
</div>

<style>
  .search { display: flex; flex-direction: column; gap: 10px; min-height: 0; flex: 1; }
  .search > input { width: 100%; }
  .list { flex: 1; min-height: 0; }
  h3 { margin: 10px 0 4px; font-size: 12px; font-weight: 500; color: var(--muted); }
  .single { display: flex; width: 100%; justify-content: space-between; gap: 10px; text-align: left; color: var(--text); }
  small { color: var(--muted); white-space: nowrap; }
  span small { margin-left: 8px; white-space: normal; }
  .light { padding: 6px 10px; }
  .modes { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 5px; }
  .modes button { min-height: 24px; padding: 1px 8px; font-size: 12px; }
</style>
