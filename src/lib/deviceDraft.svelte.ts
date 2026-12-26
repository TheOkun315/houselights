import type { Profile } from "./api";

class DeviceDraft {
  draft = $state<Profile>();
  chosen = $state<string>();
  private saved = $state<string>();
  dirty = $derived(this.draft !== undefined &&
    (this.saved === undefined || JSON.stringify($state.snapshot(this.draft)) !== this.saved));

  set(profile: Profile, chosen?: string, saved = true) {
    this.draft = profile;
    this.chosen = chosen;
    this.saved = saved ? JSON.stringify($state.snapshot(profile)) : undefined;
  }

  markSaved(profile: Profile) {
    this.saved = JSON.stringify(profile);
  }

  clear() {
    this.draft = undefined;
    this.chosen = undefined;
    this.saved = undefined;
  }
}

export const deviceDraft = new DeviceDraft();
