import { create } from "zustand";
import type { BranchName } from "../model";

export const TEMPLATES = ["Node", "Python", "Rust", "Java", "None"] as const;
export type Template = (typeof TEMPLATES)[number];

export interface InitOptions {
  message: string;
  template: Template;
  branch: BranchName;
  readme: boolean;
}

interface InitState extends InitOptions {
  update: (patch: Partial<InitOptions>) => void;
  reset: (branch: BranchName) => void;
}

const defaults: InitOptions = {
  message: "Initial commit",
  template: "Node",
  branch: "main",
  readme: true,
};

export const useInit = create<InitState>((set) => ({
  ...defaults,
  update: (patch) => set(patch),
  reset: (branch) => set({ ...defaults, branch }),
}));

export function initSteps(options: InitOptions) {
  const { branch, template, readme, message } = options;
  return [
    { title: "Repository created", command: `git init -b ${branch}` },
    { title: `.gitignore written (${template})`, command: `write .gitignore (${template})` },
    ...(readme ? [{ title: "README added", command: "write README.md" }] : []),
    { title: "38 files staged", command: "git add ." },
    { title: "First commit made", command: `git commit -m "${message}"` },
  ];
}
