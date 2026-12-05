import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";
import { checkRows } from "../../lib/initChecks";
import { useInit } from "../../state/init";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

/** Takes folders dropped on the window. Returns true while one is held over it. */
function useFolderDrop(onDrop: (path: string) => void) {
  const [over, setOver] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setOver(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop" && payload.paths[0]) onDrop(payload.paths[0]);
    });
    return () => void listening.then((stop) => stop());
  }, [onDrop]);

  return over;
}

function FolderCheck() {
  const go = useRouter((s) => s.go);
  const { path, check, error, busy, openExisting } = useInit();

  return (
    <section className="card card--raised folder-check" aria-live="polite">
      <h2 className="card__title">Folder check</h2>
      {path ? (
        <div className="folder-check__path mono selectable">{path}</div>
      ) : (
        <p className="muted">Nothing chosen yet. Looking at a folder changes nothing in it.</p>
      )}
      {path && !check && !error && (
        <p className="muted" role="status">
          Looking through the folder
        </p>
      )}
      {check && (
        <ul>
          {checkRows(check).map((row) => (
            <li key={row.title}>
              <span
                className="folder-check__dot"
                data-warn={row.warn}
                role="img"
                aria-label={row.warn ? "Warning" : "Passed"}
              />
              <div>
                <div className="folder-check__title">{row.title}</div>
                <div className="folder-check__note muted selectable">{row.note}</div>
              </div>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <p className="init__problem selectable" role="alert">
          {error}
        </p>
      )}
      {check?.isRepo && (
        <button className="btn btn--primary" disabled={busy} onClick={() => void openExisting()}>
          Open in Warren
        </button>
      )}
      {check && !check.isRepo && !check.blocked && (
        <button className="btn btn--primary" onClick={() => go({ screen: "initDetails" })}>
          Continue
        </button>
      )}
    </section>
  );
}

export function InitChoose() {
  const browse = useInit((s) => s.browse);
  const choose = useInit((s) => s.choose);
  const over = useFolderDrop(choose);

  return (
    <InitLayout step={1}>
      <header className="init__intro">
        <h1>Which folder becomes a repo?</h1>
        <p className="muted">Drop a folder on the arch, or browse. Warren checks it before touching anything.</p>
      </header>
      <div className="init__columns">
        <div className="arch" data-over={over}>
          <svg width="120" height="120" viewBox="0 0 120 120" aria-hidden="true">
            <path
              d="M20 108V62a40 40 0 0 1 80 0v46"
              fill="var(--orchid)"
              stroke="var(--ink)"
              strokeWidth="5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
            <circle cx="60" cy="80" r="10" fill="var(--pistachio)" stroke="var(--ink)" strokeWidth="3" />
          </svg>
          <strong>Drop a folder here</strong>
          <button className="btn btn--cta" onClick={() => void browse()}>
            Browse folders
          </button>
        </div>
        <FolderCheck />
      </div>
      <p className="init__footnote muted">
        A folder that is already a repo opens in Warren instead of being re-initialised.
      </p>
    </InitLayout>
  );
}
