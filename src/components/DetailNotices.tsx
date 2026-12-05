import { useState } from "react";
import { relativeTime } from "../lib/format";
import type { Backup } from "../model";
import { useDetail } from "../state/detail";
import { useRouter } from "../state/router";
import "./Notices.css";

function UndoNotice({ backup, dismissKey }: { backup: Backup; dismissKey: string }) {
  const { busy, hookAdjusted, undoRewrite, dismissUndo } = useDetail();
  const { route, go } = useRouter();
  const [asking, setAsking] = useState(false);

  const undo = async () => {
    const undone = await undoRewrite();
    // The commit on screen is no longer part of the branch.
    if (undone && route.screen === "commit") go({ screen: "repo", repoId: route.repoId });
    setAsking(false);
  };

  if (asking) {
    return (
      <div
        className="notice"
        role="alert"
        onKeyDown={(event) => {
          if (event.key !== "Escape") return;
          event.preventDefault();
          setAsking(false);
        }}
      >
        <span>
          Put {backup.branch} back to {backup.before}? Your files and staged changes stay as they
          are.
          {backup.pushed && " The new commits have been pushed, so the remote will still have them."}
        </span>
        <button className="link-btn" onClick={() => setAsking(false)} disabled={busy} autoFocus>
          Keep it
        </button>
        <button className="link-btn link-btn--danger" onClick={() => void undo()} disabled={busy}>
          {busy ? "Undoing" : "Yes, undo"}
        </button>
      </div>
    );
  }

  return (
    <div className="notice" role="status">
      <span>
        Message rewritten on {backup.branch} {relativeTime(backup.createdAt)}. The old tip{" "}
        {backup.before} is backed up.
        {hookAdjusted && " A git hook changed the message while saving it."}
      </span>
      <button className="link-btn" onClick={() => setAsking(true)} disabled={busy}>
        Undo
      </button>
      <button className="link-btn" onClick={() => dismissUndo(dismissKey)}>
        Dismiss
      </button>
    </div>
  );
}

/** Problems with the open repo, and the way back from a rewrite. */
export function DetailNotices() {
  const { repoId, error, changes, undo, dismissedUndos, dismiss, reload } = useDetail();
  const unread = useDetail((s) => s.historyError ?? s.changesError);
  const key = `${repoId}/${undo?.id}`;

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
      {unread && (
        <div className="notice notice--error" role="alert">
          <span className="notice__long selectable">{unread}</span>
          <button className="link-btn" onClick={() => void reload()}>
            Try again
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
      {undo && !dismissedUndos.includes(key) && (
        <UndoNotice key={key} backup={undo} dismissKey={key} />
      )}
    </>
  );
}
