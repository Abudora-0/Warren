import { create } from "zustand";
import { api, errorMessage, onSignInFailed, onSignedIn } from "../lib/ipc";
import { useCi } from "./ci";
import type { Account, SignIn } from "../model";

interface AccountsState {
  accounts: Account[];
  /** The code to approve on GitHub, while a sign-in is waiting. */
  signIn: SignIn | null;
  starting: boolean;
  error: string | null;
  boot: () => Promise<void>;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  openPage: () => Promise<void>;
  signOut: (id: string) => Promise<void>;
}

export const useAccounts = create<AccountsState>((set, get) => {
  let booted = false;
  // Counts finished sign-ins, so a slow `start` cannot bring back a code that is already used.
  let finished = 0;

  const attempt = async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  };

  return {
    accounts: [],
    signIn: null,
    starting: false,
    error: null,

    boot: async () => {
      if (booted) return;
      booted = true;
      await attempt(async () => {
        await onSignedIn((account) => {
          finished++;
          const others = get().accounts.filter((other) => other.id !== account.id);
          set({ accounts: [...others, account], signIn: null, error: null });
        });
        await onSignInFailed((message) => {
          finished++;
          set({ signIn: null, error: message });
        });
        set({ accounts: await api.listAccounts() });
      });
    },

    start: async () => {
      set({ starting: true, error: null });
      const before = finished;
      await attempt(async () => {
        const signIn = await api.githubSignInStart();
        if (finished === before) set({ signIn });
      });
      set({ starting: false });
    },

    cancel: async () => {
      set({ signIn: null });
      await attempt(() => api.githubSignInCancel());
    },

    openPage: () => attempt(() => api.githubOpenSignInPage()),

    signOut: (id) =>
      attempt(async () => {
        set({ accounts: await api.githubSignOut(id), error: null });
        // What a removed sign-in could see should not stay on screen.
        useCi.getState().forget();
      }),
  };
});
