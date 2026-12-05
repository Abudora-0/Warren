import { useRepos } from "../state/repos";
import "./Notices.css";

/** Problems with the last scan or action. */
export function Notices() {
  const { error, unreachable, clearError, scan } = useRepos();

  return (
    <>
      {error && (
        <div className="notice notice--error" role="alert">
          <span className="selectable">{error}</span>
          <button className="link-btn" onClick={() => void scan()}>
            Try again
          </button>
          <button className="link-btn" onClick={clearError}>
            Dismiss
          </button>
        </div>
      )}
      {unreachable.length > 0 && (
        <div className="notice" role="status">
          <span className="selectable">
            Could not finish reading {unreachable.join(", ")}. Showing what was saved earlier.
          </span>
        </div>
      )}
    </>
  );
}
