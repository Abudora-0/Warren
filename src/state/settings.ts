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

export const useSettings = create<SettingsState>((set, get) => ({
  // Placeholder until `load` reads the saved values.
  settings: {
    gitPath: null,
    defaultBranch: "main",
    trailerPatterns: [],
    liveWatch: true,
    startWithWindows: false,
    warnBeforeRewrite: true,
  },
  error: null,
  load: async () => set({ settings: await api.getSettings() }),
  update: async (patch) => {
    const settings = { ...get().settings, ...patch };
    set({ settings, error: null });
    try {
      await api.setSettings(settings);
    } catch (error) {
      // Show what is really saved, not what was asked for.
      set({ settings: await api.getSettings(), error: errorMessage(error) });
    }
  },
}));
