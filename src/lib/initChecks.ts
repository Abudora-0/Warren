import type { InitCheck } from "../model";
import { fileSize, plural } from "./format";

export interface CheckRow {
  title: string;
  note: string;
  warn: boolean;
}

/** More than this is unusual for a first commit. */
const HEAVY = 500 * 1024 * 1024;

const pass = (title: string, note: string): CheckRow => ({ title, note, warn: false });
const warn = (title: string, note: string): CheckRow => ({ title, note, warn: true });

export function checkRows(check: InitCheck): CheckRow[] {
  if (check.isRepo) return [warn("Already a git repo", "Open it in Warren instead.")];
  if (check.blocked) return [warn("Warren will not use this folder", check.blocked)];

  const [large] = check.large;
  let size = pass(
    `${plural(check.files, "file")}, ${fileSize(check.bytes)}`,
    "Small enough for a first commit.",
  );
  if (large) {
    size = warn(size.title, `${large.path} is ${fileSize(large.bytes)}. GitHub refuses files over 100 MB.`);
  } else if (check.bytes > HEAVY) {
    size = warn(size.title, "That is a lot for a first commit.");
  } else if (check.files === 0) {
    size = pass("No files to commit yet", "A README can be your first commit.");
  }

  const rules = check.hasGitignore ? "Your .gitignore" : `The ${check.template} ignore rules`;
  return [
    check.leftover
      ? warn("A .git folder from your last try", "It has no commits. Warren will carry on with it.")
      : pass("Not a git repo yet", "Safe to initialise."),
    check.parentRepo
      ? warn("Inside another repo", `${check.parentRepo} is already a repo.`)
      : pass("Not inside another repo", "No parent .git folder found."),
    size,
    ...check.junk.map((junk) =>
      warn(
        `${junk.name} found (${check.complete ? "" : "at least "}${fileSize(junk.bytes)})`,
        junk.excluded
          ? `${rules} will keep it out.`
          : "It would be committed. Choose ignore rules that leave it out.",
      ),
    ),
    ...(check.hasGitignore ? [pass("Has a .gitignore", "Warren will not overwrite it.")] : []),
    ...(check.hasReadme ? [pass("Has a README", "Warren will leave it alone.")] : []),
  ];
}
