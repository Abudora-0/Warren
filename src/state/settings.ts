import { create } from "zustand";
import { api, errorMessage } from "../lib/ipc";
import type { Settings } from "../model";

interface SettingsState {
  settings: Settings;
  /** Why the last change could not be saved. */
  error: string | null;
  load: () => Promise<void>;
  update: (patch: Partial<Settings>) => Promise<void>;
}

export const useSettings = create<SettingsState>((set, get) => {
  // Saves go one at a time, or an earlier keystroke could land after a later one.
  let saving = Promise.resolve();

  const save = async () => {
    try {
      await api.setSettings(get().settings);
    } catch (error) {
      // Show what is really saved, not what was asked for.
      set({ settings: await api.getSettings(), error: errorMessage(error) });
    }
  };

  return {
    // Placeholder until `load` reads the saved values.
    settings: {
      gitPath: null,
      defaultBranch: "main",
      trailerPatterns: [],
      liveWatch: true,
      startWithWindows: false,
      warnBeforeRewrite: true,
      offline: false,
      checkUpdates: true,
      ciStatus: true,
      ciNotifications: true,
    },
    error: null,
    load: async () => set({ settings: await api.getSettings() }),
    update: (patch) => {
      set({ settings: { ...get().settings, ...patch }, error: null });
      saving = saving.then(save, save);
      return saving;
    },
  };
});
