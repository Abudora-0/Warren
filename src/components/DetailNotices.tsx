import { useDetail } from "../state/detail";
import "./Notices.css";

/** Problems with the open repo. */
export function DetailNotices() {
  const { error, changes, dismiss } = useDetail();

  return (
    <>
      {error && (
        <div className="notice notice--error" role="alert">
          <span className="notice__long selectable">{error}</span>
          <button className="link-btn" onClick={dismiss}>
            Dismiss
          </button>
        </div>
      )}
      {changes?.inProgress && (
        <div className="notice" role="status">
          <span>
            A {changes.inProgress} is in progress. Finish or abort it in a terminal, then commit
            here.
          </span>
        </div>
      )}
    </>
  );
}
