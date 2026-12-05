import type { FileStatus } from "../model";

const NAMES: Record<FileStatus, string> = {
  M: "Modified",
  A: "Added",
  D: "Deleted",
  R: "Renamed",
  U: "Conflicted",
  "?": "Untracked",
};

export function FileStatusMark({ status }: { status: FileStatus }) {
  const added = status === "A" || status === "?";
  return (
    <span
      className="mono"
      style={{ width: 14, flex: "none", color: added ? "var(--green-dark)" : "var(--rose-dark)" }}
      title={NAMES[status]}
      aria-label={NAMES[status]}
    >
      {status}
    </span>
  );
}
