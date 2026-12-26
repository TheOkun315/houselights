<script lang="ts">
  // A macro: one button that does several things in order. Starters for an empty one, quick buttons for the usual
  // steps, each step shown at the moment it happens, and Try to run a step (or Save and run the whole macro) at once.
  import ActionEditor from "./ActionEditor.svelte";
  import type { Action, Macro, Step } from "./api";
  import { app, numberOf } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import Swatches from "./Swatches.svelte";
  import { t } from "./i18n.svelte";

  let { macro, onclose }: { macro: Macro; onclose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let draft = $state($state.snapshot(macro) as Macro);
  const scenes = $derived(app.show.scenes);
  let starterScene = $state("");

  /** When each step happens, from pressing the button: its own wait plus all those before it. */
  const times = $derived(draft.steps.reduce<number[]>((at, step, i) => [...at, (i ? at[i - 1] : 0) + step.wait], []));
  const seconds = (t: number) => (t >= 60 ? `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, "0")}` : `${+t.toFixed(1)} s`);

  function add(action: Action, wait = 0) {
    draft.steps.push({ wait, action });
  }

  // The ids ("start", "fade", "chase") are what the code goes by; the names and descriptions are looked up as shown.
  const STARTERS: { id: "start" | "fade" | "chase"; make: () => Partial<Macro> & { steps: Step[] } }[] = [
    {
      id: "start",
      make: () => ({
        steps: [
          { wait: 0, action: { do: "blackout", on: false } },
          { wait: 0, action: { do: "setMaster", level: 1, fade: 3 } },
          { wait: 0, action: { do: "fireScene", scene: starterScene, fade: null } },
        ],
      }),
    },
    {
      id: "fade",
      make: () => ({
        steps: [
          { wait: 0, action: { do: "setMaster", level: 0, fade: 4 } },
          { wait: 4, action: { do: "blackout", on: true } },
          { wait: 0.5, action: { do: "setMaster", level: 1, fade: 0 } },
        ],
      }),
    },
    {
      id: "chase",
      make: () => ({
        repeat: true,
        steps: scenes.slice(0, 3).map((s, i) => ({ wait: i ? 1 : 0, action: { do: "fireScene", scene: s.id, fade: 0.5 } as Action })),
      }),
    },
  ];

  function start(starter: (typeof STARTERS)[number]) {
    if (starter.id === "start" && !scenes.some((s) => s.id === starterScene)) return;
    const made = starter.make();
    draft.steps = made.steps;
    if (made.repeat !== undefined) draft.repeat = made.repeat;
    if (!draft.name.trim()) draft.name = t(`macro.${starter.id}Name`);
  }

  async function save(): Promise<boolean> {
    const result = $state.snapshot(draft);
    result.name = result.name.trim();
    return app.edit((s) => {
      const index = s.macros.findIndex((m) => m.id === result.id);
      if (index < 0) s.macros.push(result);
      else s.macros[index] = result;
    });
  }

  async function saveAndRun() {
    if (await save()) app.perform({ do: "runMacro", macro: draft.id });
  }

  function move(i: number, by: number) {
    const [step] = draft.steps.splice(i, 1);
    draft.steps.splice(i + by, 0, step);
  }

  function duplicate(i: number) {
    draft.steps.splice(i + 1, 0, $state.snapshot(draft.steps[i]) as Step);
  }

  let sceneToAdd = $state("");
</script>

<Modal title={t("macro.title")} width={900} disabled={!draft.name.trim() || !draft.steps.length} {onclose} onsubmit={async () => (await save()) && onclose()}>
  <div class="row">
    <!-- svelte-ignore a11y_autofocus -->
    <label class="field grow"><span>{t("macro.name")}</span><input autofocus bind:value={draft.name} placeholder={t("macro.startName")} /></label>
    <div class="field"><span>{t("macro.buttonColor")}</span><Swatches bind:color={draft.color} /></div>
  </div>

  {#if !draft.steps.length}
    <div class="starters">
      <p class="muted small">{t("macro.startFrom")}</p>
      <label class="field">{t("macro.sceneFor", { starter: t("macro.startName") })}
        <select bind:value={starterScene}>
          <option value="">{t("macro.chooseScene")}</option>
          {#each scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </select>
      </label>
      <div class="row">
        {#each STARTERS as s (s.id)}
          <button type="button" class="starter" disabled={(s.id === "chase" && scenes.length < 2) || (s.id === "start" && !scenes.some((scene) => scene.id === starterScene))} onclick={() => start(s)}>
            <b>{t(`macro.${s.id}Name`)}</b><span>{t(`macro.${s.id}About`)}</span>
          </button>
        {/each}
      </div>
    </div>
  {:else}
    <p class="muted small">{t("macro.waitsHelp")}</p>
    <ol>
      {#each draft.steps as step, i (step)}
        <li>
          <span class="when" title={t("macro.whenTitle")}>{seconds(times[i])}</span>
          <label class="row muted wait">
            {i ? t("macro.thenWait") : t("macro.wait")}
            <input type="number" min="0" step="any" value={step.wait} aria-label={t("macro.waitLabel", { step: i + 1 })}
              onchange={(e) => ((step.wait = Math.max(0, numberOf(e) ?? 0)), (step.beats = null))} /> s
            {#if step.beats != null}<span class="beats" title={t("macro.beatsTitle")}>{t("macro.beats", { beats: Math.round(step.beats * 10) / 10 })}</span>{/if}
          </label>
          <div class="grow"><ActionEditor inMacro action={step.action} onchange={(a) => (step.action = a)} /></div>
          <div class="tools">
            <button type="button" class="quiet" title={t("macro.runStepTitle")} onclick={() => app.perform($state.snapshot(step.action) as Action)}>{t("macro.runStep")}</button>
            <button type="button" class="quiet" aria-label={t("macro.moveUp")} disabled={i === 0} onclick={() => move(i, -1)}>▲</button>
            <button type="button" class="quiet" aria-label={t("macro.moveDown")} disabled={i === draft.steps.length - 1} onclick={() => move(i, 1)}>▼</button>
            <button type="button" class="quiet" aria-label={t("macro.copyStep")} title={t("macro.copyStep")} onclick={() => duplicate(i)}>⧉</button>
            <button type="button" class="quiet delete" aria-label={t("macro.deleteStep")} onclick={() => draft.steps.splice(i, 1)}>✕</button>
          </div>
        </li>
      {/each}
    </ol>
    <p class="muted small total">
      {t("macro.lastStep", { time: seconds(times.at(-1) ?? 0) })}{draft.repeat ? ` ${t("macro.repeats")}` : ""}
    </p>
  {/if}

  <div class="row add">
    <span class="muted small">{t("macro.add")}</span>
    {#if scenes.length}
      <select aria-label={t("macro.addScene")} bind:value={sceneToAdd}
        onchange={() => { if (sceneToAdd) add({ do: "fireScene", scene: sceneToAdd, fade: null }, draft.steps.length ? 1 : 0); sceneToAdd = ""; }}>
        <option value="">{t("macro.scene")}</option>
        {#each scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
      </select>
    {/if}
    <button type="button" onclick={() => add({ do: "blackout", on: true })}>{t("macro.blackoutOn")}</button>
    <button type="button" onclick={() => add({ do: "blackout", on: false })}>{t("macro.blackoutOff")}</button>
    <button type="button" onclick={() => add({ do: "setMaster", level: 1, fade: 2 })}>{t("macro.master")}</button>
    {#if app.show.cues.length}<button type="button" onclick={() => add({ do: "go" })}>{t("macro.nextCue")}</button>{/if}
    <button type="button" class="quiet" onclick={() => add(scenes.length ? { do: "fireScene", scene: scenes[0].id, fade: null } : { do: "setIntensity", target: "all", level: 1, fade: 0 })}>{t("macro.otherStep")}</button>
    <span class="grow"></span>
    <label class="row"><input type="checkbox" bind:checked={draft.repeat} /> <span>{t("macro.repeat")}</span></label>
    <button type="button" disabled={!draft.name.trim() || !draft.steps.length} title={t("macro.saveRunTitle")} onclick={saveAndRun}>{t("macro.saveRun")}</button>
  </div>
</Modal>

<style>
  ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; max-height: 46vh; overflow: auto; }
  li { display: flex; align-items: center; gap: 10px; padding: 7px 4px; border-top: 1px solid var(--line); }
  .when { min-width: 46px; font-variant-numeric: tabular-nums; color: var(--accent); font-size: 13px; text-align: right; }
  .wait { gap: 6px; font-size: 13px; white-space: nowrap; }
  .wait input { width: 58px; }
  .tools { display: flex; gap: 0; }
  .tools button { padding: 3px 7px; }
  .total { margin: 6px 4px 0; }
  .add { flex-wrap: wrap; gap: 6px; margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--line); }
  .add select { width: 150px; }
  .starters { display: grid; gap: 8px; margin: 6px 0; }
  .starters .row { gap: 10px; align-items: stretch; }
  .starter { flex: 1; display: grid; gap: 4px; text-align: left; padding: 12px 14px; }
  .starter span { color: var(--muted); font-size: 12.5px; font-weight: 400; }
</style>
