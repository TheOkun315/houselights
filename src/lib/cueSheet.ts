// File > Cue Sheet…: the open show on paper, for whoever runs the service or learns it: the cues in order with when to press
// GO, the scenes, and what starts by itself. A page of its own, opened in the Mac's browser, where it can be printed or saved.
import type { Action, Cue, Show } from "./api";
import { weekdays, named } from "./clock";
import { locale, t, tn } from "./i18n.svelte";
import { colorsOf } from "./looks";

type Child = Node | string | null | undefined | false;

const STYLE = `
  @page { margin: 14mm; }
  * { box-sizing: border-box; }
  body { font: 11pt/1.4 -apple-system, "Helvetica Neue", sans-serif; color: #111; background: #fff; max-width: 190mm; margin: 0 auto; padding: 20px; }
  header { display: flex; align-items: baseline; gap: 16px; border-bottom: 2px solid #111; padding-bottom: 6px; }
  h1 { font-size: 20pt; margin: 0; flex: 1; overflow-wrap: anywhere; }
  h2 { font-size: 13pt; margin: 20px 0 6px; break-after: avoid; }
  table { width: 100%; border-collapse: collapse; }
  thead { display: table-header-group; }
  th { text-align: start; font-size: 9pt; color: #555; border-bottom: 1px solid #888; padding: 3px 8px 3px 0; }
  td { vertical-align: top; border-bottom: 1px solid #ccc; padding: 7px 8px 7px 0; overflow-wrap: anywhere; }
  tr, .scene { break-inside: avoid; }
  .number { width: 9mm; font-weight: 700; font-variant-numeric: tabular-nums; }
  .cue { width: 34%; font-weight: 700; font-size: 12pt; }
  .soft { color: #555; font-size: 9.5pt; }
  .scenes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px 14px; }
  .scene { border-bottom: 1px solid #ccc; padding: 4px 0 6px; font-weight: 600; overflow-wrap: anywhere; }
  .strip { display: flex; height: 7px; margin-top: 4px; border: 1px solid #999; border-radius: 3px; overflow: hidden; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  button { font: inherit; padding: 6px 16px; }
  @media print { body { padding: 0; max-width: none; } button { display: none; } }
`;

/** The sheet as a whole page. Names and notes only ever go in as text. `now`: when it was made. */
export function cueSheet(show: Show, name: string, now = new Date()): string {
  const page = document.implementation.createHTMLDocument(t("cueSheet.title", { name }));
  const h = (tag: string, attributes: Record<string, string>, ...children: Child[]) => {
    const el = page.createElement(tag);
    for (const [key, value] of Object.entries(attributes)) el.setAttribute(key, value);
    el.append(...children.filter((c): c is Node | string => !!c));
    return el;
  };
  const table = (heads: string[], rows: Node[]) =>
    h("table", {}, h("thead", {}, h("tr", {}, ...heads.map((head) => h("th", {}, head)))), h("tbody", {}, ...rows));
  /** Its colours on stage. None for a scene that is dark, or only runs an effect: a black bar would say too much. */
  const strip = (sceneId: string) => {
    const scene = show.scenes.find((s) => s.id === sceneId);
    const colors = scene ? colorsOf(show, scene) : [];
    return colors.length > 0 && h("div", { class: "strip" }, ...colors.map((c) => h("span", { style: `background:${c.color};flex:${c.share}` })));
  };

  const cueRow = (cue: Cue, i: number) => {
    const scene = show.scenes.find((s) => s.id === cue.scene)?.name ?? "";
    const seconds = cue.follow?.toLocaleString(locale(), { maximumFractionDigits: 1 });
    return h("tr", {},
      h("td", { class: "number" }, String(i + 1)),
      h("td", { class: "cue" }, cue.name.trim() || scene),
      h("td", {}, cue.note?.trim(), seconds != null && i < show.cues.length - 1 && h("div", { class: "soft" }, t("cueSheet.follows", { seconds }))),
      h("td", { style: "width: 30%" }, scene, strip(cue.scene)));
  };

  const names = new Map(weekdays().map((d) => [d.day, d.short]));
  const does = (action: Action) => named(action);
  const when = (time: Show["clock"]["times"][number]) => {
    const [hour, minute] = time.at.split(":").map(Number);
    const at = new Date(2024, 0, 1, hour, minute).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });
    const day = time.date
      ? new Date(`${time.date}T12:00`).toLocaleDateString(locale(), { weekday: "short", month: "short", day: "numeric" })
      : time.days.map((d) => names.get(d)).join(", ");
    return `${day} ${at}`;
  };
  const kinds = { label: "kindLabel", group: "kindGroup", item: "kindItem", header: "kindHeader", library: "kindLibrary" } as const;
  const hows = { is: "howIs", starts: "howStarts", contains: "howContains" } as const;

  const print = h("button", { onclick: "print()" }, t("cueSheet.print"));
  page.documentElement.lang = locale() ?? "en";
  page.head.prepend(h("meta", { charset: "utf-8" }));
  page.head.append(h("style", {}, STYLE));
  page.body.append(
    h("header", {}, h("h1", {}, name), h("span", { class: "soft" }, now.toLocaleDateString(locale(), { dateStyle: "long" })), print),
    ...(show.cues.length
      ? [h("h2", {}, t("live.cueList")), table(["", t("action.cue"), t("cueSheet.when"), t("action.scene")], show.cues.map(cueRow))]
      : []),
    ...(show.scenes.length
      ? [h("h2", {}, t("live.scenes")), h("div", { class: "scenes" }, ...show.scenes.map((s) => h("div", { class: "scene" }, s.name, strip(s.id))))]
      : []),
    ...(show.clock.enabled && show.clock.times.length
      ? [h("h2", {}, t("clock.title")), table([t("clock.time"), t("action.action")], show.clock.times.map((time) => h("tr", {}, h("td", { style: "width: 40%" }, when(time)), h("td", {}, does(time.action)))))]
      : []),
    ...(show.proPresenter.enabled && show.proPresenter.rules.length
      ? [h("h2", {}, "ProPresenter"), table([t("cueSheet.slide"), t("action.action")], show.proPresenter.rules.map((rule) => h("tr", {},
          h("td", { style: "width: 60%" }, `${t(`proPresenter.${kinds[rule.kind]}`)} ${t(`proPresenter.${hows[rule.how]}`)} “${rule.text}”`), h("td", {}, does(rule.action)))))]
      : []),
    h("p", { class: "soft" }, t("cueSheet.foot", { cues: tn("showImport.cues", show.cues.length).replace(/[.。]$/, ""), scenes: tn("showImport.scenes", show.scenes.length).replace(/[.。]$/, "") })),
  );
  return `<!doctype html>\n${page.documentElement.outerHTML}`;
}
