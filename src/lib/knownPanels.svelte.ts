import type { PanelRole, Status } from "./api";

/**
 * Every touch panel that has ever connected to this Mac, by chip ID, so one that stops answering stays listed (in red)
 * until someone restarts it or removes it. Kept on this Mac (the window's own storage), not in the show. Recorded from
 * every status update, whatever screen is open.
 */
export type KnownPanel = {
  id: string; name: string; about: string; kind: string; board: string; version: string; role: PanelRole; seen: number;
  /** How it last answered, and whether its Wi-Fi was off then (only USB tells): a panel last seen on USB with its
   *  Wi-Fi off goes quiet as soon as it is unplugged, and the fix is to give it Wi-Fi, not to restart it. */
  via?: "usb" | "wifi";
  wifiOff?: boolean;
};

const KEY = "houselights.remote.knownPanels";
const KINDS: Record<string, string> = { es3c40p: "4-inch panel", cyd28: "2.8-inch panel", "cyd28-ili9341": "2.8-inch panel", cyd24: "2.4-inch panel", e32r40t: "4-inch panel" };

function load(): Record<string, KnownPanel> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

class KnownPanels {
  all = $state<Record<string, KnownPanel>>(load());

  private save() {
    try {
      localStorage.setItem(KEY, JSON.stringify(this.all));
    } catch {
      // Storage full or blocked: the list still works until LightUsher closes.
    }
  }

  /** Notes each panel answering now. Its time is kept every half minute, the rest whenever it changes. */
  record(status: Status) {
    const now = Date.now();
    // Wi-Fi first, so a panel answering both ways is recorded as on USB (a panel on USB does not use its Wi-Fi).
    const answering = [
      ...(status.wifiPanels ?? [])
        .filter((w) => w.seconds < 5)
        .map((w) => ({ id: w.id, name: w.name, about: w.about, kind: KINDS[w.board] ?? "panel", board: w.board, version: w.version, role: w.role, seconds: w.seconds, via: "wifi" as const, wifiOff: false })),
      ...status.panels.map((p) => ({
        id: p.id, name: p.name, about: p.about, kind: p.kind, board: p.board, version: p.version, role: p.role, seconds: 0,
        via: "usb" as const, wifiOff: (p.wifi?.state ?? "off") === "off",
      })),
    ];
    let changed = false;
    for (const p of answering) {
      if (!p.id) continue; // programs before 11 do not say their chip ID
      const before = this.all[p.id];
      const next: KnownPanel = {
        id: p.id, name: p.name ?? "", about: p.about ?? "", kind: p.kind, board: p.board, version: p.version, role: p.role ?? "house",
        seen: now - p.seconds * 1000, via: p.via, wifiOff: p.wifiOff,
      };
      if (!before || before.name !== next.name || before.about !== next.about || before.version !== next.version || before.role !== next.role
          || before.via !== next.via || before.wifiOff !== next.wifiOff || now - before.seen > 30_000) {
        this.all[p.id] = next;
        changed = true;
      }
    }
    if (changed) this.save();
  }

  forget(id: string) {
    delete this.all[id];
    this.save();
  }
}

export const knownPanels = new KnownPanels();
