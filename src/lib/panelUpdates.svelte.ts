import * as api from "./api";
import type { PanelRole } from "./api";
import { app } from "./app.svelte";
import { message, t } from "./i18n.svelte";

/** A touch panel that answers now, on USB or on Wi-Fi: what updating it takes. */
export type AnsweringPanel = {
  key: string; device?: string; address?: string; kind: string; board: string; version: string; name: string; id: string;
  role: PanelRole; ota: boolean; secured: boolean;
};
export type UpdateState = "waiting" | "updating" | "sent" | "back" | "failed" | "late";
export type PanelUpdate = {
  panel: AnsweringPanel; selected: boolean; state: UpdateState; reason: string;
  startedAt: number; pending: boolean; previousInstall: string; sawInstall: boolean;
};

const KIND_KEYS: Record<string, string> = { es3c40p: "remote.kind4", cyd28: "remote.kind28", "cyd28-ili9341": "remote.kind28", cyd24: "remote.kind24", e32r40t: "remote.kind4" };
export const kindOf = (board: string) => (KIND_KEYS[board] ? t(KIND_KEYS[board]) : undefined);

/** How long a panel has to come back after its update. */
const RETURN_TIMEOUT = 3 * 60 * 1000;

/**
 * Updating touch panels, apart from any screen: with twenty of them it takes ten minutes, and the lights must stay in
 * reach meanwhile. The window over it (PanelUpdatesDialog) can be closed and opened again at any time.
 */
class PanelUpdates {
  open = $state(false);
  started = $state(false);
  /** The program this batch puts on the panels. */
  version = $state(0);
  rows = $state<PanelUpdate[]>([]);
  /** Wi-Fi addresses that a program is being sent to, by this or by a panel's own Update button. */
  updating = $state<Record<string, boolean>>({});
  private working = false;
  private timer?: ReturnType<typeof setInterval>;

  readonly newest = $derived(app.status.panelProgram ?? 0);
  readonly answering = $derived.by<AnsweringPanel[]>(() => {
    const usb = app.status.panels.map((p) => ({
      key: p.device, device: p.device, address: p.wifi?.address || undefined, kind: p.kind, board: p.board, version: p.version,
      name: p.name ?? "", id: p.id ?? "", role: p.role ?? "house", ota: p.ota ?? false, secured: true,
    } satisfies AnsweringPanel));
    const wifi = (app.status.wifiPanels ?? [])
      // One plugged in by USB uses that, so it counts once.
      .filter((w) => w.seconds < 5 && !usb.some((p) => p.address === w.address || (!!w.id && p.id === w.id)))
      .map((w) => ({
        key: w.address, address: w.address, kind: kindOf(w.board) ?? t("remote.kindPanel"), board: w.board, version: w.version,
        name: w.name ?? "", id: w.id ?? "", role: w.role ?? "house", ota: w.ota ?? false, secured: Number(w.version) < 25 || (w.key ?? false),
      } satisfies AnsweringPanel));
    const byName = (a: AnsweringPanel, b: AnsweringPanel) => a.name.localeCompare(b.name, undefined, { numeric: true }) || a.key.localeCompare(b.key);
    return [...usb.sort(byName), ...wifi.sort(byName)];
  });
  /** On an older program that LightUsher can update now: over USB, or over Wi-Fi when they have room. */
  readonly outdated = $derived(
    this.answering.filter(
      (p) => p.version && Number(p.version) < this.newest && !this.installingOn(p.device) && !this.updating[p.address ?? ""] &&
        (p.device || (p.address && p.secured && ((p.board === "es3c40p" && Number(p.version) >= 9) || p.ota))),
    ),
  );
  readonly selected = $derived(this.rows.filter((row) => row.selected));
  readonly done = $derived(this.selected.filter((row) => row.state === "back").length);
  readonly failed = $derived(this.selected.filter((row) => row.state === "failed" || row.state === "late").length);
  readonly waiting = $derived(this.started ? this.selected.filter((row) => row.state === "waiting" && !row.pending).length : 0);
  /** Something is still to be sent, or on its way back. */
  readonly active = $derived(this.started && this.done + this.failed < this.selected.length);
  /** The top bar has something to say about it: it runs, or some did not make it and nobody has looked yet. */
  readonly news = $derived(!this.open && (this.active || (this.started && this.failed > 0)));

  installingOn(device?: string): boolean {
    const job = device ? app.status.installs?.[device] : undefined;
    return !!job && !job.done;
  }

  /** Update panels…: the batch that is on its way or did not all make it, else what could be updated now. */
  review() {
    if (!this.active && !(this.started && this.failed)) {
      this.version = this.newest;
      this.started = false;
      this.rows = this.outdated.map((p) => ({
        panel: { ...p }, selected: true, state: "waiting", reason: "", startedAt: 0, pending: false, previousInstall: "", sawInstall: false,
      }));
    }
    this.open = true;
  }
  /** The updates go on. A batch that is over has been read then. */
  close() {
    this.open = false;
    if (!this.active) this.started = false;
  }
  start() {
    if (this.started || !this.selected.length) return;
    this.started = true;
    this.timer ??= setInterval(() => this.look(), 500);
    void this.work();
  }
  retry(row: PanelUpdate) {
    if (row.state !== "failed" && row.state !== "late") return;
    row.state = "waiting";
    row.reason = "";
    this.timer ??= setInterval(() => this.look(), 500);
    void this.work();
  }
  /** Those not begun yet stay on their program, for another day. One that is being sent to is never cut off. */
  leaveRest() {
    for (const row of this.rows) if (row.selected && row.state === "waiting" && !row.pending) row.selected = false;
  }

  /** USB ports first, then Wi-Fi panels one by one. */
  private async work() {
    if (this.working) return;
    this.working = true;
    try {
      for (;;) {
        const waiting = this.rows.filter((row) => row.selected && row.state === "waiting");
        const next = waiting.find((row) => row.panel.device) ?? waiting[0];
        if (!next) break;
        await this.send(next);
      }
    } finally {
      this.working = false;
    }
  }

  private same(expected: AnsweringPanel, current: AnsweringPanel) {
    if (expected.board !== current.board) return false;
    // Prefer hardware identity across a reboot/address change; never match a different known ID by port alone.
    return expected.id ? current.id === expected.id : current.key === expected.key;
  }
  private returned(row: PanelUpdate) {
    return this.answering.some((p) => this.same(row.panel, p) && Number(p.version) === this.version);
  }

  private look() {
    for (const row of this.rows) {
      if (!row.selected || !row.startedAt || row.state === "back" || row.state === "failed" || row.state === "waiting") continue;
      const job = row.panel.device ? app.status.installs?.[row.panel.device] : undefined;
      // A completed job from an earlier attempt must not fail a new request before its status arrives.
      if (job && JSON.stringify(job) !== row.previousInstall) row.sawInstall = true;
      if (row.pending) continue;
      if (this.returned(row)) {
        row.state = "back";
      } else if (row.sawInstall && job?.done && job.error) {
        row.state = "failed";
        row.reason = message(job.error);
      } else if (Date.now() - row.startedAt >= RETURN_TIMEOUT) {
        row.state = "late";
      } else if (row.panel.device && (!row.sawInstall || (job && !job.done))) {
        row.state = "updating";
      } else {
        row.state = "sent";
      }
    }
    // A late one may still come back while the window is open; after that the panel's own row tells.
    if (this.active || (this.open && this.failed)) return;
    clearInterval(this.timer);
    this.timer = undefined;
    if (!this.open && this.started && !this.failed) {
      if (this.done) app.say(t("remote.updatesDone", { count: this.done }));
      this.started = false;
    }
  }

  private async send(row: PanelUpdate) {
    if (this.returned(row)) {
      row.state = "back";
      return;
    }
    const p = this.outdated.find((p) => this.same(row.panel, p));
    if (!p || this.newest !== this.version) {
      row.state = "failed";
      row.reason = this.newest !== this.version ? t("remote.newestChanged") : t("remote.panelUnavailable");
      return;
    }
    row.state = "updating";
    row.reason = "";
    row.startedAt = Date.now();
    row.pending = true;
    row.previousInstall = JSON.stringify(p.device ? app.status.installs?.[p.device] : undefined) ?? "";
    row.sawInstall = false;
    try {
      if (p.device) await api.installPanel(p.device, false);
      else await this.overWifi(p.address!, p.board);
      row.state = "sent";
    } catch (e) {
      row.state = "failed";
      row.reason = message(String(e)) || t("remote.updateNotSent");
    } finally {
      row.pending = false;
      this.look();
    }
  }

  async overWifi(address: string, board: string) {
    const [version, until] = [this.newest, Date.now() + RETURN_TIMEOUT];
    this.updating[address] = true;
    try {
      await api.updatePanel(address, board);
    } catch (e) {
      delete this.updating[address];
      throw e;
    }
    // It has its program and starts again. Until it says so, its last answer still names the old one, and nobody is to
    // send it a second time.
    const back = setInterval(() => {
      if (Date.now() < until && !this.answering.some((p) => p.address === address && Number(p.version) >= version)) return;
      clearInterval(back);
      delete this.updating[address];
    }, 500);
  }
}

export const panelUpdates = new PanelUpdates();
