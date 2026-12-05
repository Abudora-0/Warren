import { create } from "zustand";
import { api } from "../lib/ipc";
import type { Settings } from "../model";

interface SettingsState {
  settings: Settings;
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
  load: async () => set({ settings: await api.getSettings() }),
  update: async (patch) => {
    const settings = { ...get().settings, ...patch };
    set({ settings });
    await api.setSettings(settings);
  },
}));
