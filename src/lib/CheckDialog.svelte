<script lang="ts">
  // Check the lights: one after another breathes in white, and somebody says whether it works, here or on a phone.
  // What is on lives in the engine, so this only shows it: closing the window or losing this page leaves nothing behind.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import Modal from "./Modal.svelte";
  import StageView from "./StageView.svelte";
  import { t, tn } from "./i18n.svelte";

  const check = $derived(app.live?.check);
  const light = $derived(app.show.fixtures.find((f) => f.id === check?.light));
  const names = (ids: string[]) => app.show.fixtures.filter((f) => ids.includes(f.id)).map((f) => f.name).join(", ");
  /** What the plan has wrong now: broken lights not marked yet, and marked ones that work again. */
  const toMark = $derived(app.show.fixtures.filter((f) => check?.broken.includes(f.id) && !f.outOfOrder).map((f) => f.id));
  const mended = $derived(app.show.fixtures.filter((f) => check?.works.includes(f.id) && f.outOfOrder).map((f) => f.id));
  const changes = $derived(!!check && !check.light && toMark.length + mended.length > 0);
  let busy = $state(false);
  // From here the check itself keeps the dialog open. A scene that ends it closes it too: the lights are wanted, and what was
  // found waits behind Check the lights….
  $effect(() => {
    if (check?.light) app.showCheck = false;
  });
  /** Blackout and Panic come first. */
  const waits = $derived(app.live?.blackout ? t("ready.blackoutOn") : app.live?.panic ? t("ready.panicOn") : "");

  const say = (step: api.CheckStep) => app.attempt(() => api.checkLights(step));
  function answer(what: "works" | "broken" | "back") {
    if (check?.light) void say({ say: what, light: check.light });
  }
  async function close() {
    app.showCheck = false;
    if (check) await say({ say: "close" });
  }
  /** Stop, or Escape: first what was found so far, then away. */
  const leave = () => (check?.light ? say({ say: "stop" }) : close());
  async function submit() {
    if (!check) return void say({ say: "start" });
    if (check.light) return answer("works");
    if (changes && !app.locked) {
      busy = true;
      const [broken, works] = [toMark, mended];
      const done = await app.edit((s) => s.fixtures.forEach((f) => {
        if (broken.includes(f.id)) f.outOfOrder = true;
        if (works.includes(f.id)) f.outOfOrder = false;
      }));
      busy = false;
      if (!done) return;
    }
    await close();
  }
</script>

<!-- A held Return must not answer for every light. -->
<svelte:window onkeydowncapture={(e) => { if (e.repeat && (e.key === "Enter" || e.key === " ")) e.preventDefault(); }} />

{#snippet choices()}
  {#if check?.light}
    <button type="button" disabled={!check.done} onclick={() => answer("back")}>{t("check.back")}</button>
    <button type="button" class="broken" onclick={() => answer("broken")}>{t("check.broken")}</button>
  {/if}
{/snippet}

<Modal title={t("check.title")} width={640} {busy} {choices} onclose={leave} onsubmit={submit}
  submit={!check ? t("check.start") : check.light ? t("check.works") : changes && !app.locked ? t("check.mark") : t("check.close")}
  cancel={check?.light ? t("check.stop") : !check || (changes && !app.locked) ? t("check.close") : false}
  disabled={busy || (!check && (!!waits || !app.show.fixtures.length))}>
  {#if !check}
    <p>{t("check.intro")}</p>
    <p class="muted">{t("check.introPhone")}</p>
    <p class="warn">{t("check.introDark")}</p>
    {#if waits}<p class="warn"><b>{waits}</b></p>{/if}
    {#if app.status.output.connection.state !== "connected"}<p class="warn">{t("stageView.noInterface")}</p>{/if}
  {:else if check.light}
    <div class="now" aria-live="polite">
      <span class="muted">{t("check.count", { n: check.done + 1, of: check.of })}</span>
      <b>{light?.name ?? check.light}</b>
      <span class="muted">{light?.description ?? ""}</span>
    </div>
    <StageView height={260} />
    <p class="muted small">{t("check.running")}</p>
  {:else}
    <div aria-live="polite">
      {#if check.done < check.of}<p>{t("check.stopped", { n: check.done, of: check.of })}</p>{/if}
      {#if check.broken.length}<p class="warn"><b>{t("check.notWorking", { names: names(check.broken) })}</b></p>
      {:else if check.done}<p class="good"><b>{tn("check.allWork", check.done)}</b></p>{/if}
      {#if mended.length}<p>{t("check.mended", { names: names(mended) })}</p>{/if}
      {#if changes}<p class="muted small">{app.locked ? t("check.lockedHint") : t("check.markHint")}</p>{/if}
    </div>
  {/if}
</Modal>

<style>
  p { margin: 0 0 8px; }
  /* Always three lines, so that the buttons stay where they are from light to light. */
  .now { display: grid; grid-template-rows: auto 32px 20px; gap: 2px; }
  .now > * { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .now b { font-size: 24px; line-height: 1.3; }
  .broken { border-color: #ffb84d; }
  .warn { color: #ffb84d; }
  .good { color: var(--good); }
</style>
