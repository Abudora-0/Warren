import { create } from "zustand";
import { api, errorMessage } from "../lib/ipc";
import type { UpdateInfo } from "../model";

interface UpdatesState {
  /** A newer version that can be installed. */
  update: UpdateInfo | null;
  checking: boolean;
  installing: boolean;
  /** The person looked and there was nothing newer. */
  latest: boolean;
  error: string | null;
  /** The banner was put away until the next start. */
  dismissed: boolean;
  /** `asked` is false for the quiet look at start. */
  look: (asked: boolean) => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => void;
}

export const useUpdates = create<UpdatesState>((set, get) => ({
  update: null,
  checking: false,
  installing: false,
  latest: false,
  error: null,
  dismissed: false,

  look: async (asked) => {
    if (get().checking || get().installing) return;
    set({ checking: true, error: null, latest: false });
    try {
      const update = await api.checkUpdate(asked);
      set({ update, latest: asked && !update, dismissed: false });
    } catch (error) {
      // Nobody asked, so a failed look at start is not worth a message.
      if (asked) set({ error: errorMessage(error) });
    } finally {
      set({ checking: false });
    }
  },

  install: async () => {
    if (get().installing) return;
    set({ installing: true, error: null });
    try {
      await api.installUpdate();
    } catch (error) {
      set({ error: errorMessage(error) });
    } finally {
      set({ installing: false });
    }
  },

  dismiss: () => set({ dismissed: true, error: null }),
}));
