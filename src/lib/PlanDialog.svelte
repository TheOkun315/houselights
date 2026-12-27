<script lang="ts">
  // Check the playlist…: ProPresenter's playlist with what each row starts by the rules, to see before a service that a
  // name was typed differently this week. It only looks: the rules are worked out as when ProPresenter gets there.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { named } from "./clock";
  import { message, t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let plan = $state.raw<api.ProPresenterPlan | null>(null);
  let problem = $state("");
  let looking = $state(false);
  // The rules it was worked out with: they may change on another screen while this is open.
  let rules = $state.raw<api.ProPresenterRule[]>([]);
  async function look() {
    looking = true;
    problem = "";
    const now = $state.snapshot(app.show.proPresenter.rules) as api.ProPresenterRule[];
    try {
      const found = await api.proPresenterPlan();
      [plan, rules] = [found, now];
    } catch (e) {
      problem = message(String(e));
    }
    looking = false;
  }
  $effect(() => {
    void app.show.proPresenter.rules;
    void look();
  });

  /** Each row with what it does: a new look, the same rule as the item before it (nothing starts again), or nothing. */
  const rows = $derived.by(() => {
    let before: number | null = null;
    return (plan?.rows ?? []).map((row) => {
      if (row.header) return { ...row, does: "", again: false };
      const again = row.rule !== null && row.rule === before;
      before = row.rule;
      const rule = row.rule === null ? undefined : rules[row.rule];
      return { ...row, does: rule ? named(rule.action) : "", again };
    });
  });
  const unused = $derived((plan?.unused ?? []).map((i) => rules[i]?.text.trim()).filter(Boolean).map((text) => `“${text}”`));
  const onSlides = $derived(rules.some((r) => r.kind === "group" || r.kind === "label" || r.kind === "library"));
  const silent = $derived(rows.length > 0 && !onSlides && rows.every((row) => !row.does));
</script>

<Modal title={t("plan.title")} width={600} submit={t("remote.close")} cancel={false} onsubmit={onclose} {onclose}>
  {#snippet choices()}<button type="button" disabled={looking} onclick={look}>{t("plan.again")}</button>{/snippet}
  {#if problem}<p class="warn" role="alert">{problem}</p>
  {:else if plan && !rows.length}<p>{t("plan.none")}</p>
  {:else if plan}
    <p class="muted small">{t("plan.intro", { playlist: plan.playlist })}</p>
    {#if silent}<p class="warn"><b>{t("plan.silent")}</b></p>{/if}
    {#if unused.length}<p class="warn">{t("plan.unused", { names: unused.join(", ") })}</p>{/if}
    <ul>
      {#each rows as row, i (i)}
        <li class={{ header: row.header }}><span>{row.name}</span>{#if !row.header}<span class={{ muted: !row.does || row.again }}>{row.again ? t("plan.stays") : row.does ? `→ ${row.does}` : t("plan.nothing")}</span>{/if}</li>
      {/each}
    </ul>
    {#if onSlides}<p class="muted small">{t("plan.slides")}</p>{/if}
  {:else}<p class="muted">{t("proPresenter.looking")}</p>{/if}
</Modal>

<style>
  ul { list-style: none; margin: 8px 0; padding: 0; display: grid; gap: 2px; }
  li { display: grid; grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); gap: 12px; padding: 5px 8px 5px 22px; border-radius: 6px; }
  li:nth-child(even) { background: color-mix(in srgb, var(--raised) 45%, transparent); }
  li span { overflow-wrap: anywhere; }
  .header { padding-left: 8px; font-weight: 600; }
</style>
