import { useState } from "react";
import { relativeTime } from "../lib/format";
import type { Backup } from "../model";
import { useDetail } from "../state/detail";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import { useSync } from "../state/sync";
import "./Notices.css";

type Asking = "undo" | "push" | "pushMain" | null;

/** Branches whose history other people build on, which take a second confirmation. */
const SHARED = ["main", "master"];

function UndoNotice({ backup, dismissKey }: { backup: Backup; dismissKey: string }) {
  const { repoId, busy, hookAdjusted, undoRewrite, pushRewritten, dismissUndo } = useDetail();
  const { route, go } = useRouter();
  const defaultBranch = useSettings((s) => s.settings.defaultBranch);
  const cancelSync = useSync((s) => s.cancel);
  const offline = useSettings((s) => s.settings.offline);
  const [asking, setAsking] = useState<Asking>(null);
  const [understood, setUnderstood] = useState(false);

  const shared = SHARED.includes(backup.branch) || backup.branch === defaultBranch;
  const close = () => {
    setAsking(null);
    setUnderstood(false);
  };
  const escape = (event: React.KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    close();
  };

  const undo = async () => {
    const undone = await undoRewrite();
    // The commit on screen is no longer part of the branch.
    if (undone && route.screen === "commit") go({ screen: "repo", repoId: route.repoId });
    close();
  };

  const push = async (confirmedMain: boolean) => {
    await pushRewritten(confirmedMain);
    close();
  };

  if (asking === "undo") {
    return (
      <div className="notice" role="alert" onKeyDown={escape}>
        <span>
          Put {backup.branch} back to {backup.before}? Your files and staged changes stay as they are.
          {backup.pushed && " The new commits have been pushed, so the remote will still have them."}
        </span>
        <button className="link-btn" onClick={close} disabled={busy} autoFocus>
          Keep it
        </button>
        <button className="link-btn link-btn--danger" onClick={() => void undo()} disabled={busy}>
          {busy ? "Undoing" : "Yes, undo"}
        </button>
      </div>
    );
  }

  if (asking === "push") {
    return (
      <div className="notice notice--error undo-push" role="alert" onKeyDown={escape}>
        <span>
          Replace {backup.branch} on the remote with your reworded commits? Anyone who already has
          the old ones will have to reset their copy. Warren only does this if the remote still
          holds exactly what it held when you last fetched, and it never overwrites commits you do
          not have.
          <label className="undo-push__check">
            <input
              type="checkbox"
              className="check"
              checked={understood}
              onChange={(e) => setUnderstood(e.target.checked)}
              autoFocus
            />
            I understand this replaces commits on the remote
          </label>
        </span>
        <button className="link-btn" onClick={close} disabled={busy}>
          Cancel
        </button>
        <button
          className="link-btn link-btn--danger"
          disabled={!understood || busy || offline}
          onClick={() => (shared ? setAsking("pushMain") : void push(false))}
        >
          {busy ? "Pushing" : shared ? "Continue" : "Push with force-with-lease"}
        </button>
        {busy && repoId && (
          <button className="link-btn" onClick={() => void cancelSync(repoId)}>
            Stop
          </button>
        )}
      </div>
    );
  }

  if (asking === "pushMain") {
    return (
      <div className="notice notice--error" role="alert" onKeyDown={escape}>
        <span>
          {backup.branch} is the branch other people build on. Really replace it on the remote?
        </span>
        <button className="link-btn" onClick={close} disabled={busy} autoFocus>
          Keep the remote as it is
        </button>
        <button
          className="link-btn link-btn--danger"
          disabled={busy || offline}
          onClick={() => void push(true)}
        >
          {busy ? "Pushing" : `Yes, replace ${backup.branch}`}
        </button>
        {busy && repoId && (
          <button className="link-btn" onClick={() => void cancelSync(repoId)}>
            Stop
          </button>
        )}
      </div>
    );
  }

  return (
    <div className="notice" role="status">
      <span>
        Message rewritten on {backup.branch} {relativeTime(backup.createdAt)}. The old tip{" "}
        {backup.before} is backed up.
        {hookAdjusted && " A git hook changed the message while saving it."}
        {backup.forceNeeded && " The old commits are on the remote, so a normal push will be refused."}
      </span>
      {backup.forceNeeded && (
        <button
          className="link-btn"
          onClick={() => setAsking("push")}
          disabled={busy || offline}
          title={offline ? "Working offline." : undefined}
        >
          Push with force-with-lease
        </button>
      )}
      <button className="link-btn" onClick={() => setAsking("undo")} disabled={busy}>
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
