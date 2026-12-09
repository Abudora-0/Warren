import { create } from "zustand";
import { api, errorMessage, pickFolder } from "../lib/ipc";
import type {
  BranchName,
  InitCheck,
  InitOptions,
  InitPlan,
  InitReport,
  NewIdentity,
  Template,
} from "../model";
import { useRepos } from "./repos";
import { useRouter } from "./router";
import { useSettings } from "./settings";

export const TEMPLATES: readonly Template[] = ["Node", "Python", "Rust", "Java", "None"];

const defaults: InitOptions = {
  message: "Initial commit",
  branch: "main",
  template: "None",
  readme: true,
  appendGitignore: false,
  identity: null,
};

interface InitState {
  path: string | null;
  check: InitCheck | null;
  options: InitOptions;
  plan: InitPlan | null;
  report: InitReport | null;
  busy: boolean;
  error: string | null;
  /** Set once the `.git` from a failed attempt is gone. */
  removed: boolean;
  /** Offer to publish once the repo exists. */
  publishAfter: boolean;
  setPublishAfter: (value: boolean) => void;
  reset: (branch: BranchName) => void;
  browse: () => Promise<void>;
  choose: (path: string) => Promise<void>;
  openExisting: () => Promise<void>;
  retry: () => Promise<void>;
  update: (patch: Partial<InitOptions>) => void;
  loadPlan: () => Promise<void>;
  run: (identity?: NewIdentity) => Promise<void>;
  removeGit: () => Promise<void>;
}

const fresh = {
  path: null,
  check: null,
  plan: null,
  report: null,
  busy: false,
  error: null,
  removed: false,
  publishAfter: false,
};

export const useInit = create<InitState>((set, get) => {
  // Only the answer to the latest question is kept.
  let checks = 0;
  let plans = 0;

  /** Runs a command that changes something, one at a time. */
  const act = async (work: () => Promise<void>) => {
    if (get().busy) return;
    set({ busy: true, error: null });
    try {
      await work();
    } catch (error) {
      set({ error: errorMessage(error) });
    }
    set({ busy: false });
  };

  return {
    ...fresh,
    options: defaults,

    setPublishAfter: (publishAfter) => set({ publishAfter }),

    reset: (branch) => {
      checks++;
      plans++;
      set({ ...fresh, options: { ...defaults, branch } });
    },

    browse: async () => {
      const path = await pickFolder("Choose a folder to turn into a repo");
      if (path) await get().choose(path);
    },

    choose: async (path) => {
      if (get().busy) return;
      const ticket = ++checks;
      plans++;
      set({ ...fresh, path });
      try {
        const check = await api.initCheck(path);
        if (ticket !== checks) return;
        set((s) => ({
          path: check.path,
          check,
          options: {
            ...defaults,
            branch: s.options.branch,
            template: check.template,
            readme: !check.hasReadme,
          },
        }));
      } catch (error) {
        if (ticket === checks) set({ error: errorMessage(error) });
      }
    },

    openExisting: () =>
      act(async () => {
        const repo = await api.openFolder(get().path!);
        await useRepos.getState().reload();
        useRouter.getState().go({ screen: "repo", repoId: repo.id });
      }),

    // The failed attempt may have left files behind, so the folder is looked at again.
    retry: () =>
      act(async () => {
        const check = await api.initCheck(get().path!);
        plans++;
        set((s) => ({
          check,
          plan: null,
          report: null,
          options: { ...s.options, readme: s.options.readme && !check.hasReadme, appendGitignore: false },
        }));
        useRouter.getState().go({ screen: "initDetails" });
      }),

    update: (patch) => set((s) => ({ options: { ...s.options, ...patch } })),

    loadPlan: async () => {
      const { path, options } = get();
      if (!path) return;
      const ticket = ++plans;
      try {
        const plan = await api.previewInit(path, options);
        if (ticket === plans) set({ plan, error: null });
      } catch (error) {
        if (ticket === plans) set({ plan: null, error: errorMessage(error) });
      }
    },

    run: (identity) =>
      act(async () => {
        if (identity) get().update({ identity });
        const { path, options } = get();
        const report = await api.initRepo(path!, options);
        set({ report, removed: false });
        if (report.commit) await useRepos.getState().reload();
        const { route, go } = useRouter.getState();
        // The user may have walked away while it ran.
        if (route.screen === "initDetails") go({ screen: "initDone" });
      }),

    removeGit: () =>
      act(async () => {
        await api.removeGit(get().path!);
        set((s) => ({ removed: true, report: s.report && { ...s.report, removable: false } }));
        await useRepos.getState().reload();
      }),
  };
});

/** Starts turning another folder into a repo, from a clean slate. */
export function digIn() {
  useInit.getState().reset(useSettings.getState().settings.defaultBranch);
  useRouter.getState().go({ screen: "initChoose" });
}
