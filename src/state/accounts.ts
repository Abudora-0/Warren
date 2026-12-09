import { create } from "zustand";
import { api, errorMessage, onSignInFailed, onSignedIn } from "../lib/ipc";
import { useCi } from "./ci";
import type { Account, SignIn } from "../model";

interface AccountsState {
  accounts: Account[];
  /** SSH aliases from the person's ssh config, mapped to an account id. */
  aliases: Record<string, string>;
  /** The code to approve on GitHub, while a sign-in is waiting. */
  signIn: SignIn | null;
  starting: boolean;
  error: string | null;
  boot: () => Promise<void>;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  openPage: () => Promise<void>;
  signOut: (id: string) => Promise<void>;
  /** `null` removes the mapping. */
  setAlias: (alias: string, account: string | null) => Promise<void>;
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
    aliases: {},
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
        set({ accounts: await api.listAccounts(), aliases: await api.listSshAliases() });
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

    setAlias: (alias, account) =>
      attempt(async () => {
        set({ aliases: await api.setSshAlias(alias, account), error: null });
      }),

    signOut: (id) =>
      attempt(async () => {
        set({ accounts: await api.githubSignOut(id), error: null });
        // Aliases that pointed at the account went with it.
        set({ aliases: await api.listSshAliases() });
        // What a removed sign-in could see should not stay on screen.
        useCi.getState().forget();
      }),
  };
});
