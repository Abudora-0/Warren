import type { RepoStatus } from "../model";
import "./StatusDot.css";

// Decorative: always render it next to text that names the status.
export function StatusDot({ status, size = 14 }: { status: RepoStatus; size?: number }) {
  return (
    <span
      className={`status-dot status-fill--${status}`}
      style={{ width: size, height: size }}
      aria-hidden="true"
    />
  );
}
