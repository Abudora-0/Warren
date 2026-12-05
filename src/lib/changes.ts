import type { ChangedFile, FileStatus } from "../model";

export type Tick = "all" | "some" | "none";

export function tickOf(file: ChangedFile): Tick {
  if (!file.staged) return "none";
  return file.unstaged ? "some" : "all";
}

export function tickOfAll(files: ChangedFile[]): Tick {
  if (files.every((file) => tickOf(file) === "all")) return "all";
  return files.some((file) => file.staged) ? "some" : "none";
}

export const statusOf = (file: ChangedFile): FileStatus => file.unstaged ?? file.staged ?? "M";

/** The paths git needs to stage these files, or to unstage them. */
export function pathsFor(files: ChangedFile[], staging: boolean): string[] {
  return files.flatMap((file) => {
    const side = staging ? file.unstaged : file.staged;
    if (!side) return [];
    // A rename is only handled completely when both names are given.
    return side === "R" && file.oldPath ? [file.path, file.oldPath] : [file.path];
  });
}

export const fileLabel = ({ path, oldPath }: { path: string; oldPath: string | null }) =>
  oldPath ? `${oldPath} → ${path}` : path;
