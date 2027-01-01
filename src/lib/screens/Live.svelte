<script lang="ts">
  import { untrack } from "svelte";
  import * as api from "../api";
  import type { Action, Effect, Macro, Preset, Scene } from "../api";
  import { locale, t, tn, pieces } from "../i18n.svelte";
  import EffectDialog from "../EffectDialog.svelte";
  import FirstScenesDialog from "../FirstScenesDialog.svelte";
  import { PALETTE, app, faderName, inkOn, liveFaders, newId, numberOf, putFader, typing } from "../app.svelte";
  import { drag } from "../drag";
  import Modal from "../Modal.svelte";
  import MacroDialog from "../MacroDialog.svelte";
  import LiveFaders from "../LiveFaders.svelte";
  import PanelMessages from "../PanelMessages.svelte";
  import { features } from "../features.svelte";
  import RoomsNext from "../RoomsNext.svelte";
  import ClockBar from "../ClockBar.svelte";
  import HiddenHere from "../HiddenHere.svelte";
  import HandBar from "../HandBar.svelte";
  import HandoverNote from "../HandoverNote.svelte";
  import ProPresenterBar from "../ProPresenterBar.svelte";
  import ViewSwitch from "../ViewSwitch.svelte";
  import StageView from "../StageView.svelte";
  import FindDialog from "../FindDialog.svelte";
  import SceneDialog from "../SceneDialog.svelte";
  import PlaylistCuesDialog from "../PlaylistCuesDialog.svelte";
  import PastCuesDialog from "../PastCuesDialog.svelte";
  import WalkDialog from "../WalkDialog.svelte";
  import SongDialog from "../SongDialog.svelte";
  import { brokenIn, colorsOf } from "../looks";
  import { ready } from "../ready.svelte";

  const show = $derived(app.show);
  /** Nothing has been pressed since this show was opened here: the lights still have the look they had. */
  const untouched = $derived(!app.apart && app.live?.live === false && app.show.fixtures.length > 0);
  const live = $derived(app.live);
  /** Off during services, so that nobody changes a button by accident. */
  let editing = $state(false);
  $effect(() => {
    if (app.locked) editing = false;
  });
  let scene = $state<Scene>();
  let macro = $state<Macro>();
  let songing = $state(false);
  let fromPlaylist = $state(false);
  let fromPast = $state(false);
  let walking = $state(false);
  /** The effect being made ("new") or changed. */
  let effecting = $state<Effect | "new">();
  const effectOf = (id: string) => show.effects?.find((e) => e.id === id);
  let stageOpen = $state(localStorage.getItem("live.stage") !== "closed");
  $effect(() => localStorage.setItem("live.stage", stageOpen ? "open" : "closed"));
  /** Cues shown as one slim line: more of the list fits, and a drag has less far to go. This Mac's own view, not the
   *  show's; the ids of other shows' cues stay for when those are opened again. */
  let folded = $state<string[]>((() => { try { return JSON.parse(localStorage.getItem("live.folded") ?? "[]"); } catch { return []; } })());
  $effect(() => { try { localStorage.setItem("live.folded", JSON.stringify(folded.slice(-1000))); } catch { /* full: only not remembered */ } });
  const allFolded = $derived(show.cues.length > 0 && show.cues.every((c) => folded.includes(c.id)));
  const fold = (id: string) => (folded = folded.includes(id) ? folded.filter((x) => x !== id) : [...folded, id]);
  function foldAll() {
    const others = folded.filter((id) => !show.cues.some((c) => c.id === id));
    folded = allFolded ? others : [...others, ...show.cues.map((c) => c.id)];
  }
  /** The look for when something goes wrong, its button under GO. */
  const safe = $derived(show.scenes.find((s) => s.id === show.safeLook));
  let creating = $state(false);
  /** Making a first set of scenes. */
  let first = $state(false);
  /** The button something is being dragged onto. */
  let dropOn = $state<string | null>(null);
  let cueList: HTMLDivElement;
  /** Where in the cue list a dragged scene would go: before this cue, or at the end. */
  let cueAt = $state<number | null>(null);
  let selectedCue = $state<string | null>(null);
  let selectionUse = $state(0);
  /** How wide the scenes' off button is in this language, so a scene's name keeps clear of it. */
  let offWidth = $state(38);

  const current = $derived(show.cues.findIndex((c) => c.id === live?.cue));
  const next = $derived(show.cues[current + 1]);
  const previous = $derived(show.cues[current - 1]);
  const selected = $derived(show.cues.find((c) => c.id === selectedCue));
  /** The current cue, when its scene is not on any more: somebody started another one, and GO goes on from here all the same. */
  const left = $derived.by(() => {
    const cue = show.cues[current];
    return cue && live && !live.panic && !live.blackout && !live.scenes.includes(cue.scene) && show.scenes.some((s) => s.id === cue.scene) ? cue : undefined;
  });
  const dark = $derived.by(() => {
    const coming = show.scenes.find((s) => s.id === next?.scene);
    return coming ? brokenIn(show, coming) : [];
  });
  // A selection belongs only to this show; it never changes the engine's cue position.
  $effect(() => {
    void show;
    selectedCue = null;
  });
  $effect(() => {
    if (editing || selectedCue === live?.cue || !selected) selectedCue = null;
  });
  $effect(() => {
    void selectionUse;
    if (selectedCue === null) return;
    const timeout = setTimeout(() => (selectedCue = null), 30_000);
    return () => clearTimeout(timeout);
  });
  function selectCue(id: string) {
    selectedCue = id === live?.cue ? null : id;
    selectionUse += 1;
  }
  /** The look a scene, a cue or GO would give, while the pointer rests on it. */
  let peeked = $state<{ name: string; lights: api.Live["fixtures"] }>();
  let peeking: ReturnType<typeof setTimeout> | undefined;
  function peek(name: string, action: Action) {
    unpeek();
    if (editing || !stageOpen || document.body.classList.contains("dragging")) return;
    const mine = (peeking = setTimeout(async () => {
      // Quietly nothing when the engine has no time for it.
      const lights = await api.preview(action).catch(() => undefined);
      if (lights && peeking === mine) peeked = { name, lights };
    }, 350));
  }
  function unpeek() {
    clearTimeout(peeking);
    peeking = peeked = undefined;
  }
  // The stage itself is what counts as soon as something is pressed, here or anywhere else.
  const pressed = $derived(JSON.stringify([live?.scenes, live?.cue, live?.panic, live?.blackout]));
  $effect(() => {
    void pressed;
    untrack(unpeek);
    return () => clearTimeout(peeking);
  });
  /** For a button that shows its look while the pointer rests on it. */
  const peeks = (name: string, action: Action) => ({ onpointerenter: () => peek(name, action), onpointerleave: unpeek, onpointerdown: unpeek });
  function runCue(id: string) {
    selectionUse += 1;
    app.perform({ do: "goToCue", cue: id });
  }
  function cueKeydown(e: KeyboardEvent, id: string) {
    if (editing) return;
    if (e.code === "Space") {
      keydown(e);
      // Suppress native button activation, including repeated Space keydowns.
      e.preventDefault();
    } else if (e.key === "Enter") {
      if (e.defaultPrevented) return;
      e.preventDefault();
      if (!e.repeat && !typing() && !scene && !macro && !document.querySelector("dialog[open]")) runCue(id);
    }
  }
  $effect(() => {
    if (current < 0) return;
    requestAnimationFrame(() => {
      const row = cueList?.querySelector<HTMLElement>(".cue.current");
      if (!row || !cueList) return;
      if (row.offsetTop < cueList.scrollTop) cueList.scrollTop = row.offsetTop;
      else if (row.offsetTop + row.offsetHeight > cueList.scrollTop + cueList.clientHeight)
        cueList.scrollTop = row.offsetTop + row.offsetHeight - cueList.clientHeight;
    });
  });
  function times(s: Scene) {
    if (!Object.keys(s.look).length && !s.presets.length) {
      if (s.effects?.length) return t("live.effectOverlay");
      return editing ? t("live.emptyDrop") : t("live.notRecorded");
    }
    // At most two decimals, in the reader's own way of writing numbers (0.96, 0,96).
    const n = (x: number) => x.toLocaleString(locale(), { maximumFractionDigits: 2 });
    return s.fadeOut === null || s.fadeOut === s.fade ? t("live.seconds", { n: n(s.fade) }) : t("live.fadeTimes", { fadeIn: n(s.fade), fadeOut: n(s.fadeOut ?? 0) });
  }
  const sceneName = (id: string) => show.scenes.find((s) => s.id === id)?.name ?? "";

  const presetOf = (id: string) => show.presets.find((p) => p.id === id);
  /** The colours each scene puts on stage, for the strip on its button. */
  const strips = $derived(new Map(show.scenes.map((s) => [s.id, colorsOf(show, s)])));

  /** Puts the dragged button where the one it was dropped on is. */
  function reorder(list: "scenes" | "macros", from: string, to: string) {
    if (from === to) return;
    app.edit((s) => {
      const items = s[list] as { id: string }[];
      const at = items.findIndex((x) => x.id === to);
      const [item] = items.splice(items.findIndex((x) => x.id === from), 1);
      items.splice(at, 0, item);
    });
  }

  function dragButton(e: PointerEvent, list: "scenes" | "macros", item: { id: string; name: string; color: string }) {
    // Scenes go into the cue list at any time, and change places while the buttons are edited.
    if (app.locked || (!editing && list === "macros")) return;
    const attribute = list === "scenes" ? "scene" : "macro";
    const targets = [...(editing ? [`[data-${attribute}]`] : []), ...(list === "scenes" ? ["[data-cues]"] : [])];
    drag(e, {
      label: item.name,
      color: item.color,
      targets: targets.join(", "),
      ...(editing ? {} : { press: e.currentTarget as HTMLElement, pull: 24 }),
      over: (t, y) => {
        dropOn = t?.dataset[attribute] ?? null;
        cueAt = t && t === cueList ? cuePlace(y) : null;
      },
      drop: (t, y) => (t === cueList ? addCue(item.id, show.cues[cuePlace(y)]?.id, true) : reorder(list, item.id, t.dataset[attribute]!)),
    });
  }
  /** A cue moves up or down the list, also while the buttons are not edited. Which one is on stage stays. */
  let moving = $state<string | null>(null);
  function dragCue(e: PointerEvent, id: string) {
    if (app.locked || (e.target as HTMLElement).closest("input, select, label, .tools")) return;
    const from = show.cues.findIndex((c) => c.id === id);
    const cue = show.cues[from];
    // Where it is already, before itself or before the next one, is no move.
    const place = (y: number) => { const at = cuePlace(y); return at === from || at === from + 1 ? null : at; };
    drag(e, {
      label: cue.name || sceneName(cue.scene),
      color: show.scenes.find((s) => s.id === cue.scene)?.color ?? "#888",
      targets: "[data-cues]",
      press: e.currentTarget as HTMLElement,
      pull: 12,
      over: (t, y) => {
        moving = t ? id : null;
        cueAt = t ? place(y) : null;
      },
      drop: (_, y) => {
        const at = place(y);
        const before = at === null ? undefined : show.cues[at]?.id;
        if (at === null) return false;
        app.edit((s) => {
          const index = s.cues.findIndex((c) => c.id === id);
          if (index < 0) return;
          const [item] = s.cues.splice(index, 1);
          const to = before ? s.cues.findIndex((c) => c.id === before) : -1;
          s.cues.splice(to < 0 ? s.cues.length : to, 0, item);
        });
      },
    });
  }
  /** Before which cue a scene dropped at this height goes. Near an edge, a long list moves along. */
  function cuePlace(y: number) {
    const box = cueList.getBoundingClientRect();
    if (y < box.top + 30) cueList.scrollTop -= 10;
    else if (y > box.bottom - 30) cueList.scrollTop += 10;
    const rows = [...cueList.querySelectorAll(".cue")].map((row) => row.getBoundingClientRect());
    const at = rows.findIndex((row) => y < row.top + row.height / 2);
    return at < 0 ? rows.length : at;
  }

  function dragPreset(e: PointerEvent, p: Preset) {
    drag(e, {
      label: p.name,
      color: p.color,
      targets: "[data-scene]",
      over: (t) => (dropOn = t?.dataset.scene ?? null),
      drop: (t) => {
        const id = t.dataset.scene!;
        app.edit((s) => {
          const target = s.scenes.find((x) => x.id === id)!;
          if (!target.presets.includes(p.id)) target.presets.push(p.id);
        });
      },
    });
  }

  function dragEffect(e: PointerEvent, fx: Effect) {
    drag(e, {
      label: fx.name,
      color: fx.color,
      targets: "[data-scene]",
      over: (t) => (dropOn = t?.dataset.scene ?? null),
      drop: (t) => {
        const id = t.dataset.scene!;
        app.edit((s) => {
          const target = s.scenes.find((x) => x.id === id)!;
          target.effects ??= [];
          if (!target.effects.includes(fx.id)) target.effects.push(fx.id);
        });
      },
    });
  }

  function takeEffectOut(sceneId: string, effectId: string) {
    app.edit((s) => {
      const target = s.scenes.find((x) => x.id === sceneId)!;
      target.effects = (target.effects ?? []).filter((id) => id !== effectId);
    });
  }

  function takeOut(sceneId: string, presetId: string) {
    app.edit((s) => {
      const target = s.scenes.find((x) => x.id === sceneId)!;
      target.presets = target.presets.filter((id) => id !== presetId);
    });
  }

  function move(list: "scenes" | "macros" | "cues", index: number, by: number) {
    app.edit((s) => {
      const items = s[list] as { id: string }[];
      const [item] = items.splice(index, 1);
      items.splice(index + by, 0, item);
    });
  }

  const remove = (list: "scenes" | "macros" | "cues", id: string) =>
    app.edit((s) => {
      (s[list] as { id: string }[]) = s[list].filter((item) => item.id !== id);
    });

  function editCue(id: string, part: object) {
    app.edit((s) => Object.assign(s.cues.find((c) => c.id === id)!, part));
  }

  /** The cue whose × was pressed: asked about first, since it can happen during a service. */
  let removing = $state<string | null>(null);
  const leaving = $derived(show.cues.find((c) => c.id === removing));
  /** A dragged one arrives folded, so the next has less far to go; any other one looks like the rest of the list. */
  function addCue(sceneId: string, before?: string, slim = allFolded) {
    const name = sceneName(sceneId);
    const id = newId(name);
    if (slim) folded = [...folded, id];
    app.edit((s) => {
      // By its id: another change may still have been on its way when it was dropped.
      const at = before ? s.cues.findIndex((c) => c.id === before) : -1;
      s.cues.splice(at < 0 ? s.cues.length : at, 0, { id, name, scene: sceneId, fade: null, follow: null });
    });
  }

  /** Space on a button reached with the keyboard (Tab) presses that button, not GO. A mouse click does not leave focus
   *  showing, so Space after clicking a scene still means GO. */
  function onControl(): boolean {
    const el = document.activeElement;
    // Cue options use Enter to run; Space still advances the live sequence.
    if (!editing && el instanceof HTMLElement && el.matches(".go-to[role='option']")) return false;
    if (el instanceof HTMLSelectElement || (el instanceof HTMLElement && el.isContentEditable)) return true;
    return (el instanceof HTMLButtonElement || (el instanceof HTMLInputElement && el.type === "checkbox") || el instanceof HTMLAnchorElement || el?.tagName === "SUMMARY") && el.matches(":focus-visible");
  }

  /** The names of the scenes that were on before the last press, for the button that goes back to them. */
  const before = $derived((app.live?.before ?? []).map((id) => show.scenes.find((s) => s.id === id)?.name).filter(Boolean).join(", "));

  /** Those whose tool is on, and whatever is running: that has to be there to be stopped. */
  const macros = $derived(show.macros.filter((m) => features.on(m.song ? "songs" : "macros") || live?.macros.includes(m.id)));

  /** Looking for a scene, cue or macro by name. */
  let finding = $state(false);
  const manyButtons = $derived(show.scenes.length + show.cues.length + show.macros.length > 12);

  function keydown(e: KeyboardEvent) {
    if (e.key.toLowerCase() === "f" && e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey && !editing && !document.querySelector("dialog[open]")) {
      e.preventDefault();
      finding = true;
      return;
    }
    // T taps the tempo, like the Tap button in the top bar.
    if (e.key.toLowerCase() === "t" && !e.metaKey && !e.ctrlKey && !e.altKey && !typing() && !document.querySelector("dialog[open]") && app.beats) {
      e.preventDefault();
      app.perform({ do: "tapTempo" });
      return;
    }
    if (e.code !== "Space" || e.repeat || e.defaultPrevented || typing() || onControl() || scene || macro || editing || document.querySelector("dialog[open]")) return;
    e.preventDefault();
    app.perform({ do: "go" });
  }
</script>

<svelte:window onkeydown={keydown} />

{#snippet tools(list: "scenes" | "macros" | "cues", id: string, index: number, edit?: () => void)}
  <div class="tools">
    <button class="quiet" aria-label={t("live.moveEarlier")} disabled={index === 0} onclick={() => move(list, index, -1)}>{list === "cues" ? "▲" : "◀"}</button>
    <button class="quiet" aria-label={t("live.moveLater")} disabled={index === show[list].length - 1} onclick={() => move(list, index, 1)}>{list === "cues" ? "▼" : "▶"}</button>
    {#if edit}<button class="quiet" onclick={edit}>{t("live.edit")}</button>{/if}
    {#if list === "scenes"}<button class="quiet" title={t("live.runOnLights")} onclick={() => app.perform({ do: "fireScene", scene: id, fade: null })}>{t("live.run")}</button>{/if}
    {#if list === "macros"}<button class="quiet" title={t("live.runMacroOnLights")} onclick={() => app.perform({ do: "runMacro", macro: id })}>{t("live.run")}</button>{/if}
    <button class="quiet delete" onclick={() => remove(list, id)}>{t("live.delete")}</button>
  </div>
{/snippet}

{#if finding}<FindDialog {strips} onclose={() => (finding = false)} />{/if}

<div class="layout">
  <div class="pads scroll">
    <HandoverNote />
    <!-- The stage as it looks now, at the top so it stays in view while scene buttons, GO and macros change it.
         Open or not is remembered. -->
    <details class="stage-view" bind:open={stageOpen}>
      <summary><h2>{t("live.stage")}</h2><span class="muted small">{#if !app.apart}{t(untouched ? "live.notYet" : "live.stagePreview")}{/if}{#if show.scenes.length && !editing}{app.apart ? "" : " · "}{t("live.peekHint")}{/if}</span></summary>
      <div class="stage-box"><div class="which"><ViewSwitch /></div>
        <StageView height={210} preview={peeked} />
        <!-- Over the picture, so that no button moves when the first press takes it away. -->
        {#if untouched && !peeked}
          <div class="first-press" role="note"><span>{t("live.firstPress")}</span><button onclick={() => (ready.open = true)}>{t("monitor.readyButton")}</button></div>
        {/if}
      </div>
    </details>
    <!-- Only by hand, a set time left out and the building's switches are real, and nothing in practice may be. -->
    {#if !app.apart}<HandBar />{/if}
    <ProPresenterBar />
    {#if !app.apart}<ClockBar />{/if}
    <LiveFaders />
    <PanelMessages />
    {#if !app.apart}<RoomsNext within={30} />{/if}
    <div class="row head">
      <h2 class="grow">{t("live.scenes")}</h2>
      {#if !editing}
        {#if manyButtons}<button class="quiet" title={t("find.title")} onclick={() => (finding = true)}>{t("find.button")} <small class="muted">⌘F</small></button>{/if}
        <!-- Always there, so nothing moves when there is something to go back to. Panic has its own undo. -->
        <button class="before" title={t("live.beforeHint")} disabled={!app.live?.before || app.live.panic} onclick={() => app.perform({ do: "lookBefore" })}>
          <span>↶ {t("live.before")}</span>{#if before}<small>{before}</small>{/if}</button>
      {/if}
      {#if editing && show.fixtures.length}<button class="quiet" title={t("first.intro")} onclick={() => (first = true)}>{t("first.open")}</button>{/if}
      {#if editing && (features.on("presets") || features.on("macros"))}<button onclick={() => (creating = true)}>{t("live.newScene")}</button>{/if}
      {#if !app.locked}<button class={{ on: editing }} aria-pressed={editing} onclick={() => (editing = !editing)}>{editing ? t("live.doneEditing") : t("live.editButtons")}</button>{/if}
    </div>
    {#if editing}
      <p class="editing-banner" role="status">{#each pieces("live.editingBanner") as p}{#if p.slot === "title"}<b>{t("live.editingButtons")}</b>{:else}{p.text}{/if}{/each}</p>
      <div class="presets">
        <HiddenHere which="presets" />
        {#if features.on("presets")}
        <div class="row">
          <b class="grow">{t("live.presets")}</b>
          <span class="muted small">{t("live.presetsHelp")}</span>
        </div>
        <div class="row">
          {#each show.presets as p (p.id)}
            <button class="tag chip" style:--color={p.color} title={t("live.dragPresetHint")} onpointerdown={(e) => dragPreset(e, p)} onclick={() => ((app.editingPreset = p.id), (app.tab = "Stage"))}>{p.name}</button>
          {:else}
            <span class="muted small">{#each pieces("live.noPresets") as p}{#if p.slot === "stage"}<button class="quiet" onclick={() => (app.tab = "Stage")}>{t("live.stage")}</button>{:else if p.slot === "save"}<b>{t("live.savePreset")}</b>{:else}{p.text}{/if}{/each}</span>
          {/each}
        </div>
        {/if}
        {#if features.on("macros")}
        <div class="row">
          <b class="grow">{t("live.effects")}</b>
          <span class="muted small">{t("live.effectsHelp")}</span>
          <button onclick={() => (effecting = "new")}>{t("live.newEffect")}</button>
        </div>
        <div class="row">
          {#each show.effects ?? [] as fx (fx.id)}
            <button class="tag chip" style:--color={fx.color} title={t("live.dragEffectHint")} onpointerdown={(e) => dragEffect(e, fx)} onclick={() => (effecting = fx)}>✦ {fx.name}</button>
          {:else}
            <span class="muted small">{t("live.noEffects")}</span>
          {/each}
        </div>
        {/if}
        <div class="row">
          <b class="grow">{t("live.faders")}</b>
          <span class="muted small">{t("live.fadersHelp")}</span>
        </div>
        <div class="row">
          {#each [api.STAGE, ...show.groups.map((g) => g.id)] as id (id)}
            <label class="row small"><input type="checkbox" checked={liveFaders(show).includes(id)} onchange={(e) => { const on = e.currentTarget.checked; app.edit((s) => putFader(s, id, on)); }} /> {faderName(id)}</label>
          {/each}
        </div>
      </div>
    {/if}
    <div class={["grid", { editing }]} style:--off-width="{offWidth}px">
      {#each show.scenes as s, i (s.id)}
        {const active = $derived(live?.scenes.includes(s.id))}
        <!-- svelte-ignore a11y_no_static_element_interactions (the button inside works by keyboard; dragging is extra) -->
        <div class={["pad", { active, target: dropOn === s.id }]} data-scene={s.id} style:--color={s.color} style:--ink={inkOn(s.color)} onpointerdown={(e) => dragButton(e, "scenes", s)}>
          <button class="fire" aria-pressed={active} {...peeks(s.name, { do: "fireScene", scene: s.id, fade: null })} onclick={() => editing ? (scene = s) : app.perform({ do: "fireScene", scene: s.id, fade: null })}>
            <b>{s.name}</b><span>{times(s)}{#if s.effects?.length}{" · ✦ "}{s.effects.map((id) => effectOf(id)?.name).filter(Boolean).join(", ")}{/if}</span>
            {#if Object.keys(s.look).length || s.presets.length}
              <span class="strip" title={t("live.whatItPutsOnStage")} aria-hidden="true">
                {#each strips.get(s.id) ?? [] as c (c.color)}<i style:background={c.color} style:flex-grow={c.share}></i>{/each}
              </span>
            {/if}
          </button>
          {#if editing}
            {#if s.presets.length || s.effects?.length}
              <div class="row used">
                {#each s.presets as id (id)}
                  <span class="tag" style:--color={presetOf(id)?.color}>{presetOf(id)?.name}<button aria-label={t("live.takeOut", { item: presetOf(id)?.name ?? "", scene: s.name })} onclick={() => takeOut(s.id, id)}>×</button></span>
                {/each}
                {#each s.effects ?? [] as id (id)}
                  <span class="tag" style:--color={effectOf(id)?.color}>✦ {effectOf(id)?.name}<button aria-label={t("live.takeOut", { item: effectOf(id)?.name ?? "", scene: s.name })} onclick={() => takeEffectOut(s.id, id)}>×</button></span>
                {/each}
              </div>
            {/if}
            {@render tools("scenes", s.id, i, () => (scene = s))}
          {:else if active}
            <button class="off" bind:offsetWidth={offWidth} aria-label={t("live.turnOff", { name: s.name })} onclick={() => app.perform({ do: "releaseScene", scene: s.id, fade: null })}>{t("live.off")}</button>
          {/if}
        </div>
      {:else}
        <p class="empty wide"><img class="art" src="/art/empty-scenes.png" alt="" width="180" height="120" />{#each pieces("live.noScenes") as p}{#if p.slot === "stage"}<button onclick={() => (app.tab = "Stage")}>{t("live.stage")}</button>{:else if p.slot === "record"}<b>{t("live.recordScene")}</b>{:else}{p.text}{/if}{/each}
          {#if show.fixtures.length && !app.locked}<span class="first"><button class="primary" onclick={() => (first = true)}>{t("first.open")}</button><small>{t("first.offer")}</small></span>{/if}</p>
      {/each}
    </div>

    <HiddenHere which="macros" />
    <HiddenHere which="songs" />
    {#if features.on("macros") || features.on("songs") || macros.length}
    <div class="row head">
      <h2 class="grow">{t("live.macros")}</h2>
      {#if !app.locked}
      {#if features.on("songs")}<button onclick={() => (songing = true)}>{t("song.button")}</button>{/if}
      {#if features.on("macros")}<button onclick={() => (macro = { id: newId("macro"), name: "", color: PALETTE[5], repeat: false, steps: [] })}>{t("live.newMacro")}</button>{/if}
      {/if}
    </div>
    <div class={["grid", { editing }]}>
      {#each macros as m (m.id)}
        {const i = $derived(show.macros.indexOf(m))}
        {const active = $derived(live?.macros.includes(m.id))}
        {const progress = $derived(live?.macroProgress?.find((p) => p.id === m.id))}
        <!-- svelte-ignore a11y_no_static_element_interactions (the button inside works by keyboard; dragging is extra) -->
        <div class={["pad", { active, target: dropOn === m.id }]} data-macro={m.id} style:--color={m.color} style:--ink={inkOn(m.color)} onpointerdown={(e) => dragButton(e, "macros", m)}>
          <button class="fire" aria-pressed={active} title={active && (m.repeat || m.song) && !editing ? t("live.runningPressToStop") : undefined} onclick={() => editing ? (macro = m) : app.perform({ do: "runMacro", macro: m.id })}>
            <b>{m.name}</b>
            <span>{active && progress && progress.steps > 1 && !editing ? t("live.macroStep", { step: progress.done + 1, steps: progress.steps, n: Math.ceil(progress.nextIn) }) : active ? ((m.repeat || m.song) && !editing ? t("live.runningPressToStop") : t("live.running")) : m.repeat ? tn("live.stepsRepeats", m.steps.length) : tn("live.steps", m.steps.length)}</span>
            {#if active && progress && progress.steps > 1}<i class="progress" style:width="{(100 * progress.done) / progress.steps}%"></i>{/if}
          </button>
          {#if editing}{@render tools("macros", m.id, i, () => (macro = m))}
          <!-- A repeating macro and a song stop with their own button; this one would start again. -->
          {:else if active && !m.repeat && !m.song}<button class="off" aria-label={t("live.stopMacro", { name: m.name })} onclick={() => app.perform({ do: "stopMacro", macro: m.id })}>{t("live.stop")}</button>{/if}
        </div>
      {:else}
        <p class="empty wide"><img class="art" src="/art/empty-macros.png" alt="" width="180" height="120" />{t("live.noMacros")}</p>
      {/each}
    </div>
    {/if}

  </div>

  <section class="panel cues">
    <div class="cues-top"><h2 class="grow">{t("live.cueList")}</h2>{#if show.cues.length > 1}<button class="quiet" title={t("live.foldHint")} onclick={foldAll}>{t(allFolded ? "live.unfoldAll" : "live.foldAll")}</button>{/if}{#if show.cues.length > 1}<button class="quiet" title={t("walk.hint")} onclick={() => (walking = true)}>{t("walk.open")}</button>{/if}</div>
    <div class={["scroll list", { open: cueAt !== null, end: cueAt === show.cues.length }]} data-cues bind:this={cueList} role={editing ? undefined : "listbox"} aria-label={editing ? undefined : t("live.cues")}>
      {#each show.cues as c, i (c.id)}
        {const slim = $derived(folded.includes(c.id))}
        <div class={["cue", { slim, current: i === current, next: c === next, past: i < current, selected: selectedCue === c.id, before: cueAt === i, moving: moving === c.id }]} role={editing ? undefined : "presentation"} onpointerdown={(e) => dragCue(e, c.id)}>
          <button class="quiet fold" aria-expanded={!slim} aria-label={t(slim ? "live.unfoldCue" : "live.foldCue", { name: c.name || sceneName(c.scene) })} onclick={() => fold(c.id)}><span aria-hidden="true">{slim ? "▸" : "▾"}</span></button>
          <button class="go-to" role={editing ? "button" : "option"} aria-selected={editing ? undefined : selectedCue === c.id}
            title={editing ? t("live.runCueNow") : t("live.cueHint")}
            {...peeks(c.name || sceneName(c.scene), { do: "goToCue", cue: c.id })}
            onclick={() => editing ? runCue(c.id) : selectCue(c.id)}
            ondblclick={() => { if (!editing) runCue(c.id); }}
            onkeydown={(e) => cueKeydown(e, c.id)}>
            <span class="number">{i + 1}</span>
            <span class="grow"><b>{c.name}</b><small>{sceneName(c.scene)}</small>{#if c.note && !editing}<small class="note">{c.note}</small>{/if}
              <span class="strip" aria-hidden="true">{#each strips.get(c.scene) ?? [] as x (x.color)}<i style:background={x.color} style:flex-grow={x.share}></i>{/each}</span></span>
            {#if i === current}<em>{t(left ? "live.cuePlace" : "live.on")}</em>{:else if c === next}<em>{t("live.next")}</em>{/if}
            {#if selectedCue === c.id}<em class="selection-label">{t("live.selected")}</em>{/if}
          </button>
          {#if !app.locked && (slim || !editing)}
            <button class="quiet away" title={t("live.removeCue", { name: c.name || sceneName(c.scene) })} aria-label={t("live.removeCue", { name: c.name || sceneName(c.scene) })} onclick={() => (removing = c.id)}>✕</button>
          {/if}
          {#if editing && !slim}
            <div class="row edit">
              <input aria-label={t("live.cueName")} value={c.name} onchange={(e) => editCue(c.id, { name: e.currentTarget.value })} />
              <label>{t("live.cueFade")} <input type="number" min="0" step="0.1" placeholder={t("live.scene")} value={c.fade} onchange={(e) => editCue(c.id, { fade: numberOf(e) })} /></label>
              <label>{t("live.cueFollow")} <input type="number" min="0" step="0.1" placeholder={t("live.go")} value={c.follow} onchange={(e) => editCue(c.id, { follow: numberOf(e) })} /></label>
              <input class="note-input" maxlength="160" aria-label={t("live.cueNote")} placeholder={t("live.cueNotePlaceholder")} value={c.note ?? ""} onchange={(e) => editCue(c.id, { note: e.currentTarget.value.trim() })} />
            </div>
            {@render tools("cues", c.id, i)}
          {/if}
        </div>
      {:else}
        <p class="empty">{t("live.noCues")}</p>
      {/each}
    </div>
    {#if selected && selected.id !== live?.cue && !editing}
      <div class="cue-selection">
        <p>{#each pieces("live.selectedCue") as p}{#if p.slot === "name"}<b>{selected.name}</b>{:else}{p.text}{/if}{/each}</p>
        <button onclick={() => { if (selected) runCue(selected.id); }}>{t("live.runThisCueNow")}</button>
      </div>
    {/if}
    {#if show.cues.length && !editing && !app.locked}
      <p class="hint">{t("live.cueEditHint")}</p>
    {/if}
    {#if show.scenes.length && !app.locked}
      <select aria-label={t("live.addSceneAria")} value="" onchange={(e) => { addCue(e.currentTarget.value); e.currentTarget.value = ""; }}>
        <option value="" disabled>{t("live.addScene")}</option>
        {#each show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
      </select>
    {/if}
    {#if !app.locked && show.scenes.length && app.status.proPresenter.link === "connected"}
      <button title={t("playlistCues.hint")} onclick={() => (fromPlaylist = true)}>{t("playlistCues.open")}</button>
    {/if}
    {#if !app.locked && show.scenes.length && (editing || !show.cues.length)}
      <button title={t("pastCues.hint")} onclick={() => (fromPast = true)}>{t("pastCues.open")}</button>
    {/if}
    {#if app.live?.followIn != null}
      <div class="follow"><span>{next ? t("live.followsIn", { name: next.name, n: Math.ceil(app.live.followIn) }) : t("live.movesOnIn", { n: Math.ceil(app.live.followIn) })}</span><button class="quiet" onclick={() => app.perform({ do: "stopCues" })}>{t("live.stopAuto")}</button></div>
    {/if}
    <div class="cue-names">
      <p class="now"><span class="grow"><span class="muted">{t("live.current")}</span> {show.cues[current]?.name ?? t("live.none")}</span>
        <!-- Its scene and not the cue itself, which would count down to the next one again. -->
        {#if left && !editing}<button title={t("live.cueLookHint")} {...peeks(left.name || sceneName(left.scene), { do: "fireScene", scene: left.scene, fade: left.fade ?? null })}
          onclick={() => left && app.perform({ do: "fireScene", scene: left.scene, fade: left.fade ?? null })}>↶ {t("live.cueLook")}</button>{/if}</p>
      <p><span class="muted">{t("live.nextLabel")}</span> {next?.name ?? t("live.endOfList")}</p>
      {#if dark.length}<p class="dark" role="status">⚠ {t("live.cueBroken", { names: dark.join(", ") })}</p>{/if}
      {#if next?.note}<p class="when" title={t("live.cueNote")}>{next.note}</p>{/if}
    </div>
    <div class="transport">
      <button class="back" title={previous ? t("live.backTo", { name: previous.name }) : t("live.back")} onclick={() => app.perform({ do: "back" })} disabled={current <= 0 && app.live?.followIn == null}><span>{t("live.back")}</span>{#if previous}<small>{previous.name}</small>{/if}</button>
      <button class="primary" {...(next ? peeks(next.name || sceneName(next.scene), { do: "go" }) : {})} onclick={() => app.perform({ do: "go" })} disabled={!next}>{#if next}<span>{#each pieces("live.goCue") as p}{#if p.slot === "name"}<b>{next.name}</b>{:else}{p.text}{/if}{/each}</span><small>{editing ? t("live.goRunsLive") : t("live.spaceInFront")}</small>{:else}{t("live.endOfList")}{/if}</button>
    </div>
    {#if safe && !editing}
      <button class={["safe", { on: live?.safe }]} aria-pressed={!!live?.safe} title={t("live.safeHint")} {...peeks(safe.name, { do: "safeLook" })} onclick={() => app.perform({ do: "safeLook" })}>
        <span>{t("live.safe")}</span><small>{live?.safe && live.byHand ? t("live.safeOn") : safe.name}</small></button>
    {:else if !app.locked && show.scenes.length}
      <select class="safe-choice" aria-label={t("live.safe")} title={t("live.safeHint")} value={show.safeLook ?? ""} onchange={(e) => { const id = e.currentTarget.value || null; app.edit((s) => { s.safeLook = id; }); }}>
        <option value="">{t(safe ? "live.safeNone" : "live.safeChoose")}</option>
        {#each show.scenes as s (s.id)}<option value={s.id}>{t("live.safe")}: {s.name}</option>{/each}
      </select>
    {/if}
    <button class="quiet" onclick={() => app.openRemoteSection("propresenter")}>{t("live.controlFromProPresenter")}</button>
  </section>
</div>

{#if leaving && !app.locked}
  <Modal title={t("live.removeCue", { name: leaving.name || sceneName(leaving.scene) })} submit={t("live.removeOk")} width={380} onclose={() => (removing = null)}
    onsubmit={() => { const id = removing; removing = null; if (id) remove("cues", id); }}>
    <p>{t("live.removeCueNote")}</p>
  </Modal>
{/if}
{#if scene}<SceneDialog {scene} onclose={() => (scene = undefined)} />{/if}
{#if creating}<SceneDialog empty onclose={() => (creating = false)} />{/if}
{#if first}<FirstScenesDialog onclose={() => (first = false)} />{/if}
{#if macro}<MacroDialog {macro} onclose={() => (macro = undefined)} />{/if}
{#if fromPlaylist}<PlaylistCuesDialog onclose={() => (fromPlaylist = false)} />{/if}
{#if fromPast}<PastCuesDialog onclose={() => (fromPast = false)} />{/if}
{#if walking}<WalkDialog onclose={() => (walking = false)} />{/if}
{#if songing}<SongDialog onclose={() => (songing = false)} />{/if}
{#if effecting}<EffectDialog effect={effecting === "new" ? undefined : effecting} onclose={() => (effecting = undefined)} />{/if}

<style>
  .layout { display: grid; grid-template-columns: 1fr 320px; gap: var(--sp-5); min-height: 0; }
  .cue-names p { margin: 0; overflow-wrap: anywhere; }
  /* As high with its button as without, so GO stays where it is. */
  .cue-names .now { display: flex; align-items: center; gap: 8px; min-height: 32px; }
  .cue-names .now button { flex: none; min-height: 30px; padding: 3px 10px; font-size: 12px; }
  .cue-names .dark { color: var(--muted); font-size: 12px; }
  /* When to press GO for the next cue: where the eye goes before pressing. */
  .cue-names .when { color: var(--accent); font-weight: 600; }
  .cue .note { display: block; color: var(--accent); font-style: italic; }
  .edit .note-input { flex: 1 1 100%; }
  .editing-banner { padding: 10px; border: 1px solid var(--accent); border-radius: 6px; }
  .head { margin: 4px 0 10px; }
  /* The buttons beside it go to a second line rather than over it. */
  .head h2 { min-width: max-content; }
  .before { display: inline-flex; align-items: center; gap: 8px; min-width: 0; max-width: 320px; white-space: nowrap; }
  .before span { flex: none; }
  .before small { min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--muted); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: var(--sp-4); margin-bottom: 22px; }
  .wide { grid-column: 1 / -1; border: 1px dashed var(--line); border-radius: 9px; }
  /* A picture above the words when a list is empty (art by ChatGPT). */
  .empty .art { display: block; margin: 0 auto 8px; opacity: 0.95; }
  .first { display: grid; justify-items: center; gap: 6px; margin-top: 14px; }
  .pad { position: relative; display: grid; align-content: start; }
  .fire { display: grid; align-content: center; justify-items: start; gap: 2px; min-height: 84px; padding: 10px 14px; text-align: left; border-left: 6px solid var(--color); border-radius: 9px; }
  .fire b { font-size: 17px; font-weight: 600; overflow-wrap: anywhere; }
  .fire span { font-size: var(--fs-small); color: var(--muted); }
  .active .fire { background: var(--color); border-color: var(--color); color: var(--ink); }
  /* How far a running macro has got: a thin line along the bottom of its button. */
  .fire { position: relative; overflow: hidden; }
  .fire .progress { position: absolute; left: 0; bottom: 0; height: 4px; background: var(--ink); opacity: 0.55; transition: width 0.4s; }
  .active .fire span { color: inherit; }
  /* Empty when the scene leaves everything dark. */
  .go-to .strip { display: flex; gap: 1px; height: 4px; margin-top: 5px; max-width: 160px; border-radius: 2px; overflow: hidden; background: #0007; }
  .fire .strip { display: flex; gap: 1px; justify-self: stretch; height: 6px; margin-top: 7px; border-radius: 3px; overflow: hidden; background: #0007; box-shadow: 0 0 0 1px #ffffff14; }
  .active .fire .strip { opacity: 1; box-shadow: 0 0 0 1px #0004; }
  .strip i { flex-basis: 0; min-width: 4px; }
  /* A button keeps its size as it lights up or a macro runs: the ones below must not move while someone reaches for
     one. So the Off badge sits at the bottom right, over the end of the strip and of the times. */
  .grid:not(.editing) .pad { align-content: stretch; }
  .fire > span { justify-self: stretch; }
  .pad.active:has(.off) .strip { margin-right: calc(var(--off-width) + 2px); }
  .pad.active:has(.off) .fire > span:not(.strip) { mask-image: linear-gradient(to left, transparent calc(var(--off-width) - 4px), #000 calc(var(--off-width) + 14px)); }
  [data-macro] .fire > span { min-height: 2lh; }
  /* A long help line wraps rather than running over its heading. */
  .presets .row > b { flex: 1 0 auto; }
  .off { position: absolute; right: 8px; bottom: 7px; min-height: 26px; background: #0006; color: #fff; border-color: transparent; }
  .off:hover:not(:disabled) { background: #000a; }
  /* No wider than its button: in some languages these words are longer. */
  .tools { display: flex; flex-wrap: wrap; justify-content: space-between; }
  .tools button { padding-inline: 6px; }
  .editing .pad { touch-action: none; }
  .editing .fire { cursor: grab; }
  .pad.target .fire { outline: 2px solid var(--accent); outline-offset: 2px; }
  .used { gap: 4px; padding: 6px 0 0; }
  .presets { display: grid; gap: 8px; margin-bottom: 16px; padding: 10px 12px; border: 1px dashed var(--line); border-radius: 9px; }
  .chip { min-height: 30px; padding: 3px 12px; font-size: 13px; cursor: grab; touch-action: none; }
  .cues { display: grid; grid-template-rows: auto minmax(0, 1fr); grid-auto-rows: auto; overflow-y: auto; gap: var(--sp-4); min-width: 0; }
  .list { min-height: 0; position: relative; }
  .hint { margin: 0; font-size: 12px; color: var(--muted); }
  .cue { border-bottom: 1px solid var(--line); border-left: 4px solid transparent; padding: 2px 0; }
  .cue.past { opacity: 0.55; }
  /* Where a dragged scene would go. */
  .list.open { outline: 2px dashed var(--accent); outline-offset: 2px; border-radius: 6px; }
  .cue.moving { opacity: 0.4; }
  .cue.before { box-shadow: inset 0 3px 0 var(--accent); opacity: 1; }
  .list.end:has(.cue) .cue:last-child { box-shadow: inset 0 -3px 0 var(--accent); opacity: 1; }
  .cue.current { border-left-color: var(--accent); background: color-mix(in srgb, var(--accent) 13%, transparent); }
  .cue.next { border-left-color: #7eafff; background: #7eafff12; }
  .cue.selected { outline: 2px solid var(--muted); outline-offset: -2px; }
  .cue.selected.past { opacity: 1; }
  .cue-selection { display: grid; gap: var(--sp-3); padding: 8px; border: 1px solid var(--line); border-radius: 6px; }
  .cue-selection p { margin: 0; overflow-wrap: anywhere; font-size: var(--fs-small); }
  .go-to .selection-label { color: var(--muted); font-weight: 700; }
  .go-to .grow { min-width: 0; overflow-wrap: anywhere; }
  .go-to { display: flex; width: 100%; align-items: center; gap: var(--sp-4); text-align: left; background: none; border-color: transparent; padding: 7px 8px; }
  .number { color: var(--muted); width: 20px; font-variant-numeric: tabular-nums; }
  .go-to b { display: block; font-size: var(--fs-label); font-weight: 600; }
  small { color: var(--muted); }
  em { font-style: normal; font-size: 12px; color: var(--muted); }
  .current em { color: var(--accent); font-weight: 700; }
  .next em { color: #a8c8ff; font-weight: 700; }
  .follow { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 0 8px 5px 38px; color: var(--accent); font-size: 12px; }
  .follow .quiet { flex: none; min-height: 28px; }
  .edit { flex-wrap: wrap; padding: 4px 8px; color: var(--muted); font-size: 12px; }
  .edit input { width: 72px; }
  .edit > input { width: 100%; }
  .transport { display: grid; grid-template-columns: 1fr 2.4fr; gap: var(--sp-3); }
  .transport button { min-height: 62px; font-size: var(--fs-title); }
  /* "Back" on top, the cue it goes back to underneath (in full in its tooltip), so it fits in any language. */
  .transport .back { display: grid; align-content: center; justify-items: center; gap: 2px; min-width: 0; line-height: 1.15; }
  .transport .back span, .transport .back small { display: block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .transport .primary { display: grid; align-content: center; justify-items: center; gap: 2px; min-width: 0; font-size: 21px; line-height: 1.15; }
  .transport .primary span { display: block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .transport .primary b { font-weight: 700; }
  /* Its own colour and a gap from GO: found at once, and not pressed by mistake. */
  .safe { display: flex; align-items: center; justify-content: center; gap: 8px; min-width: 0; min-height: 42px; margin-top: 6px; border: 1px solid #4f9d74; background: color-mix(in srgb, #4f9d74 16%, transparent); }
  .safe span { flex: none; font-weight: 650; }
  .safe small { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); }
  .safe.on { background: #7fd6a4; border-color: #7fd6a4; color: #0d2117; }
  .safe.on small { color: inherit; }
  .safe-choice { min-height: 42px; margin-top: 6px; }
  .transport small { font-size: 11px; color: inherit; opacity: 0.7; font-weight: 400; }
  /* The left column scrolls (scenes, macros and the stage view can be taller than the window). */
  .pads { min-height: 0; padding-bottom: var(--sp-4); }
  .stage-view { margin-bottom: var(--sp-4); }
  .stage-view summary { display: flex; align-items: baseline; gap: 10px; cursor: pointer; margin-bottom: 8px; }
  .stage-view summary h2 { margin: 0; }
  .stage-box { position: relative; }
  .which { position: absolute; right: 8px; bottom: 8px; z-index: 2; opacity: .75; }
  .which:hover, .which:focus-within { opacity: 1; }
  .which :global(button) { min-height: 26px; padding: 2px 9px; font-size: 12px; }
  .first-press { position: absolute; inset: auto 8px 8px; display: flex; align-items: center; gap: 12px; padding: 8px 10px; border: 1px solid var(--accent); border-radius: 8px; background: color-mix(in srgb, var(--raised) 94%, transparent); font-size: var(--fs-small); }
  .first-press span { flex: 1; min-width: 0; }
  .first-press button { flex: none; }
  .cues-top { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 2px 8px; }
  .cues-top h2 { margin: 0; }
  .cues-top button { padding-inline: 6px; white-space: nowrap; }
  .layout { grid-template-columns: minmax(0, 1fr) 340px; }
  .fire { gap: 4px; min-height: 92px; box-shadow: inset 0 1px 0 var(--edge); }
  .fire .strip { height: 9px; }
  .go-to .strip { height: 6px; max-width: 190px; }
  .go-to { min-height: 72px; padding: 10px 8px; }
  .go-to b { font-size: 15px; line-height: 1.4; }
  .cue.past { opacity: 0.75; }
  .number { flex: none; }
  .cue { display: grid; grid-template-columns: 24px minmax(0, 1fr) auto; }
  .cue > :global(:not(.fold, .go-to, .away)) { grid-column: 1 / -1; }
  .cue > .away { padding: 0; width: 26px; min-height: 28px; color: var(--muted); font-size: 11px; }
  .cue > .away:hover:not(:disabled) { color: var(--bad); }
  .cue > .fold { padding: 0; min-height: 28px; color: var(--muted); font-size: 11px; }
  .go-to { padding-left: 2px; }
  .cue.slim { padding: 0; }
  .slim .go-to { min-height: 30px; padding-block: 3px; }
  .slim .go-to small, .slim .go-to .strip { display: none; }
  .slim .go-to b { font-size: 13px; line-height: 1.5; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .current em, .next em { padding: 3px 5px; border-radius: 4px; background: #0003; }
  .presets { gap: 12px; padding: 14px; background: #1e212566; border-style: solid; }
  .presets .row { gap: 8px; }
  .chip { min-height: 34px; }
  .used { gap: 6px; padding-top: 8px; }
  .editing .pad { padding-bottom: 8px; border-bottom: 1px solid var(--line); }
  .transport { border-top: 1px solid var(--line); padding-top: 10px; }
  @media (max-width: 1100px) { .layout { grid-template-columns: minmax(0, 1fr) 300px; } }
</style>
