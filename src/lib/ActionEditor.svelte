<script lang="ts">
  import { app, faderName, liveFaders, numberOf } from "./app.svelte";
  import { STAGE, type Action, type Target } from "./api";
  import { t } from "./i18n.svelte";

  let { action, onchange, inMacro = false, numbers = !inMacro }: {
    action: Action;
    onchange: (action: Action) => void;
    /** Macros cannot start macros. */
    inMacro?: boolean;
    /** Something comes in with a number to use as a level: a fader, an OSC message. */
    numbers?: boolean;
  } = $props();

  const show = $derived(app.show);
  /** The kinds in the order shown. Each one's label is the key `action.<kind>`. */
  const KINDS: Action["do"][] = [
    "fireScene", "releaseScene", "toggleScene", "setIntensity", "moveFader", "setColor", "setMaster", "blackout",
    "go", "back", "goToCue", "stopCues", "lookBefore", "safeLook", "runMacro", "panic", "tapTempo", "setTempo",
  ];
  const kinds = $derived(
    KINDS.filter((kind) => {
      if (kind.endsWith("Scene")) return show.scenes.length > 0;
      // For a button somebody presses, not for what runs by itself: that is what it stops.
      if (kind === "safeLook") return action.do === kind || (!!show.safeLook && numbers);
      if (kind === "goToCue") return show.cues.length > 0;
      if (kind === "runMacro") return !inMacro && show.macros.length > 0;
      return true;
    }),
  );

  function create(kind: Action["do"]): Action {
    const level = numbers ? null : 1;
    switch (kind) {
      case "fireScene":
      case "releaseScene":
      case "toggleScene":
        return { do: kind, scene: "scene" in action ? action.scene : show.scenes[0].id, fade: null };
      case "goToCue":
        return { do: kind, cue: show.cues[0].id };
      case "runMacro":
        return { do: kind, macro: show.macros[0].id };
      // Only the button beside a running macro does this: it is not offered here.
      case "stopMacro":
        return { do: kind, macro: "" };
      case "setMaster":
        return { do: kind, level, fade: 0 };
      case "blackout":
        return { do: kind, on: null };
      case "setIntensity":
        return { do: kind, target: "all", level, fade: 0 };
      case "moveFader":
        return { do: kind, fader: liveFaders(show)[0] ?? STAGE, level };
      case "setColor":
        return { do: kind, target: "all", color: "#ffffff", fade: 0 };
      case "setTempo":
        return { do: kind, bpm: Math.round(app.live?.tempo ?? 120) };
      default:
        return { do: kind };
    }
  }

  const targetKey = (t: Target) => (typeof t === "string" ? t : "group" in t ? `g:${t.group}` : `f:${t.fixture}`);
  const targetOf = (key: string): Target =>
    key === "all" || key === "house" ? key : key.startsWith("g:") ? { group: key.slice(2) } : { fixture: key.slice(2) };
  const change = (part: object) => onchange({ ...action, ...part } as Action);
</script>

<div class="row">
  <select aria-label={t("action.action")} value={action.do} onchange={(e) => onchange(create(e.currentTarget.value as Action["do"]))}>
    {#each kinds as kind (kind)}<option value={kind}>{t(`action.${kind}`)}</option>{/each}
  </select>

  {#if "scene" in action}
    <select aria-label={t("action.scene")} value={action.scene} onchange={(e) => change({ scene: e.currentTarget.value })}>
      {#each show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
    </select>
  {:else if "cue" in action}
    <select aria-label={t("action.cue")} value={action.cue} onchange={(e) => change({ cue: e.currentTarget.value })}>
      {#each show.cues as c, i (c.id)}<option value={c.id}>{i + 1}. {c.name}</option>{/each}
    </select>
  {:else if "macro" in action}
    <select aria-label={t("action.macro")} value={action.macro} onchange={(e) => change({ macro: e.currentTarget.value })}>
      {#each show.macros as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
    </select>
  {:else if action.do === "moveFader"}
    <select aria-label={t("live.faders")} value={action.fader} onchange={(e) => change({ fader: e.currentTarget.value })}>
      {#each [STAGE, ...show.groups.map((g) => g.id)] as id (id)}<option value={id}>{faderName(id)}</option>{/each}
    </select>
  {:else if action.do === "setTempo"}
    <label class="bpm"><input type="number" min="40" max="240" step="1" aria-label={t("action.bpm")} value={action.bpm} onchange={(e) => change({ bpm: Math.min(240, Math.max(40, Number(e.currentTarget.value) || 120)) })} /> {t("action.bpm")}</label>
  {:else if action.do === "blackout"}
    <select aria-label={t("action.blackout")} value={String(action.on)} onchange={(e) => change({ on: JSON.parse(e.currentTarget.value) })}>
      <option value="true">{t("action.on")}</option><option value="false">{t("action.off")}</option><option value="null">{t("action.switchOver")}</option>
    </select>
  {/if}

  {#if "target" in action}
    <select aria-label={t("action.lights")} value={targetKey(action.target)} onchange={(e) => change({ target: targetOf(e.currentTarget.value) })}>
      <option value="all">{t("action.allLights")}</option>
      {#if action.target === "house" || show.fixtures.some((f) => f.house)}<option value="house">{t("action.houseLights")}</option>{/if}
      {#each show.groups as g (g.id)}<option value="g:{g.id}">{g.name}</option>{/each}
      {#each show.fixtures as f (f.id)}<option value="f:{f.id}">{f.name}</option>{/each}
    </select>
  {/if}
  {#if "level" in action}
    {#if numbers}
      <select
        aria-label={t("action.levelSource")}
        value={action.level === null ? "message" : "fixed"}
        onchange={(e) => change({ level: e.currentTarget.value === "message" ? null : 1 })}
      >
        <option value="message">{t("action.levelFromMessage")}</option><option value="fixed">{t("action.fixedLevel")}</option>
      </select>
    {/if}
    {#if action.level !== null}
      <label class="row">
        <input type="number" aria-label={t("action.levelPercent")} min="0" max="100" value={Math.round(action.level * 100)}
          onchange={(e) => change({ level: Math.min(100, Math.max(0, numberOf(e) ?? 0)) / 100 })} />%
      </label>
    {/if}
  {/if}
  {#if "color" in action}
    <input type="color" aria-label={t("action.color")} value={action.color} onchange={(e) => change({ color: e.currentTarget.value })} />
  {/if}
  {#if "fade" in action}
    <label class="row muted">
      {t("action.fade")}
      <input type="number" min="0" step="any" placeholder={"scene" in action ? t("action.own") : "0"} value={action.fade}
        onchange={(e) => change({ fade: numberOf(e) ?? ("scene" in action ? null : 0) })} /> s
    </label>
  {/if}
</div>

<style>
  input[type="number"] { width: 70px; }
  input[type="color"] { width: 44px; padding: 2px; }
  .row { gap: 6px; }
</style>
