import { create } from "zustand";
import { suggestedRoots } from "../mock/data";
import type { Settings } from "../model";

interface SettingsState {
  roots: string[];
  settings: Settings;
  removeRoot: (path: string) => void;
  update: (patch: Partial<Settings>) => void;
}

export const useSettings = create<SettingsState>((set) => ({
  roots: suggestedRoots,
  settings: {
    gitPath: "C:\\Program Files\\Git\\cmd\\git.exe",
    gitVersion: "2.47.1",
    defaultBranch: "main",
    trailerPatterns: ["Co-Authored-By: *", "Generated with *"],
    liveWatch: true,
    startWithWindows: false,
    warnBeforeRewrite: true,
  },
  removeRoot: (path) => set((s) => ({ roots: s.roots.filter((root) => root !== path) })),
  update: (patch) => set((s) => ({ settings: { ...s.settings, ...patch } })),
}));
