// Sample data for the init screens, which are not wired to git yet.

export const folderChecks = [
  { title: "Not a git repo yet", note: "Safe to initialise.", warn: false },
  { title: "Not inside another repo", note: "No parent .git folder found.", warn: false },
  { title: "38 files, 2.1 MB", note: "Small enough for a first commit.", warn: false },
  {
    title: "node_modules found (412 MB)",
    note: "Warren will exclude it with a .gitignore.",
    warn: true,
  },
];

export const initTarget = {
  name: "recipe-api",
  path: "D:\\Projects\\recipe-api",
  firstCommit: "e19a4c7",
};
