<script lang="ts">
  // From the booth to touch panels somewhere else in the building, without anybody leaving the service: the message fills
  // a panel's screen until somebody there taps it, and this list then says so. Only with panels that can show one.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { locale, message, t } from "./i18n.svelte";
  import { knownPanels } from "./knownPanels.svelte";

  const MESSAGE_PROGRAM = 47;
  const LENGTH = 120;
  const LAST = "houselights.live.messagePanels";

  /** Panels that are off just now too: they show it once they are back. */
  const panels = $derived(
    Object.values(knownPanels.all).filter((p) => Number(p.version) >= MESSAGE_PROGRAM).sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id)),
  );
  const nameOf = (id: string) => knownPanels.all[id]?.name || t("remote.unnamedKind", { kind: message(knownPanels.all[id]?.kind ?? "panel") });
  const messages = $derived(app.status.messages ?? []);
  const quick = $derived([t("messages.quick1"), t("messages.quick2"), t("messages.quick3")]);

  let writing = $state(false);
  let text = $state("");
  let ticked = $state((localStorage.getItem(LAST) ?? "").split(" "));
  /** With one panel there is nothing to choose. */
  const chosen = $derived(panels.length === 1 ? [panels[0]!.id] : panels.map((p) => p.id).filter((id) => ticked.includes(id)));

  /** Panels that answer now. "All" is these: one that is off would show an old message hours later, when it is plugged in. */
  const on = $derived.by(() => {
    const answering = [...app.status.panels, ...(app.status.wifiPanels ?? []).filter((p) => p.seconds < 5)].map((p) => p.id);
    return panels.map((p) => p.id).filter((id) => answering.includes(id));
  });
  const allOn = $derived(on.length > 0 && on.length === chosen.length && on.every((id) => chosen.includes(id)));
  const tick = (id: string) => (ticked = chosen.includes(id) ? chosen.filter((c) => c !== id) : [...chosen, id]);

  /** The same words on several panels are one message, with who has seen it. */
  const groups = $derived([...new Set(messages.map((m) => m.text))].map((words) => ({ words, list: messages.filter((m) => m.text === words) })));

  const time = (at: number) => new Date(at * 1000).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });

  /** How long a message has waited for a tap, by the minute, so the booth notices when nobody comes. */
  const LATE = 3;
  let now = $state(Date.now());
  $effect(() => {
    if (!messages.some((m) => m.state !== "seen")) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(timer);
  });
  const minutes = (m: api.PanelMessage) => Math.floor((now / 1000 - m.sent) / 60);
  const ago = (n: number) => new Intl.RelativeTimeFormat(locale(), { style: "short" }).format(-n, "minute");

  async function send(e: SubmitEvent) {
    e.preventDefault();
    const sent = await app.attempt(async () => {
      await api.panelMessage(chosen, text);
      return true;
    });
    if (!sent) return;
    localStorage.setItem(LAST, chosen.join(" "));
    writing = false;
    text = "";
  }
</script>

{#if panels.length || messages.length}
  <div class="messages">
    {#if writing}
      <form onsubmit={send}>
        {#if panels.length > 1}
          <div class="to" role="group" aria-label={t("messages.panels")}>
            {#if on.length > 1}<button type="button" class={{ on: allOn }} aria-pressed={allOn} onclick={() => (ticked = allOn ? [] : on)}>{t("messages.allOn")}</button>{/if}
            {#each panels as p (p.id)}
              <button type="button" class={{ on: chosen.includes(p.id), away: !on.includes(p.id) }} aria-pressed={chosen.includes(p.id)}
                title={on.includes(p.id) ? undefined : t("messages.away")} onclick={() => tick(p.id)}>{nameOf(p.id)}</button>
            {/each}
          </div>
        {/if}
        <!-- svelte-ignore a11y_autofocus -->
        <input autofocus onkeydown={(e) => { if (e.key === "Escape") writing = false; }} bind:value={text} maxlength={LENGTH} list="quick-messages" autocomplete="off" aria-label={t("messages.text")} placeholder={t("messages.text")} />
        <datalist id="quick-messages">{#each quick as q (q)}<option value={q}></option>{/each}</datalist>
        <button class="primary" disabled={!chosen.length || !text.trim()}>{t("messages.send")}</button>
        <button type="button" onclick={() => (writing = false)}>{t("modal.cancel")}</button>
      </form>
    {:else if panels.length}
      <button title={t("messages.hint")} onclick={() => (writing = true)}>{t("messages.open")}</button>
    {/if}
    {#each groups as group (group.words)}
      {#if group.list.length > 1}
        <div class="group" role="group" aria-label={group.words}>
          <p class="head"><b class="text">{group.words}</b>
            {@render waited(group.list)}
            <span class="state">{t("messages.seenBy", { seen: group.list.filter((m) => m.state === "seen").length, all: group.list.length })}</span>
            <button class="quiet" onclick={() => app.attempt(() => Promise.all(group.list.map((m) => api.panelMessageClear(m.panel))))}>{group.list.every((m) => m.state === "seen") ? t("messages.remove") : t("messages.takeBackAll")}</button></p>
          {#each group.list as m (m.panel)}{@render line(m, false)}{/each}
        </div>
      {:else}
        {@render line(group.list[0]!, true)}
      {/if}
    {/each}
  </div>
{/if}

{#snippet waited(list: api.PanelMessage[])}
  {const open = $derived(list.filter((m) => m.state !== "seen"))}
  {const n = $derived(Math.max(0, ...open.map(minutes)))}
  {#if n > 0}<span class={["ago", { late: n >= LATE }]}>{ago(n)}</span>{/if}
{/snippet}

{#snippet line(m: api.PanelMessage, words: boolean)}
      <p class={["message", m.state]} role="status">
        <b>{nameOf(m.panel)}</b>
        {#if words}<span class="text">{m.text}</span>{@render waited([m])}{/if}
        <span class="state">{m.state === "seen" ? t("messages.seen", { time: time(m.at) }) : m.state === "shown" ? t("messages.shown") : t("messages.waiting")}</span>
        <button class="quiet" onclick={() => app.attempt(() => api.panelMessageClear(m.panel))}>{m.state === "seen" ? t("messages.remove") : t("messages.takeBack")}</button>
      </p>
{/snippet}

<style>
  .messages { display: grid; gap: 8px; justify-items: start; margin: 0 0 12px; }
  form { display: flex; flex-wrap: wrap; gap: 8px; width: 100%; }
  form input { flex: 1; min-width: 220px; }
  .to { display: flex; flex-wrap: wrap; gap: 6px; width: 100%; }
  .to button { max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .to .on { background: var(--accent); border-color: var(--accent); color: #1b1405; font-weight: 600; }
  .to .away { border-style: dashed; }
  .to .away:not(.on) { color: var(--muted); }
  .group { display: grid; gap: 4px; justify-items: start; max-width: 100%; }
  .group .head { display: flex; align-items: center; gap: 10px; max-width: 100%; }
  .message { display: flex; align-items: center; gap: 10px; margin: 0; padding: 4px 4px 4px 12px; max-width: 100%; border-radius: 8px; border-left: 4px solid var(--accent); background: var(--raised); }
  .text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state, .ago { color: var(--muted); white-space: nowrap; }
  .ago.late { color: var(--accent); font-weight: 600; }
  .message.waiting { border-left-color: var(--bad); }
  .message.seen { border-left-color: var(--good); }
  .seen .state { color: var(--good); }
</style>
