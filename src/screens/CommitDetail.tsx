import { useEffect, useState } from "react";
import { DetailNotices } from "../components/DetailNotices";
import { DiffPanel } from "../components/DiffPanel";
import { EditMessage } from "../components/EditMessage";
import { FileStatusMark } from "../components/FileStatus";
import { HistoryAside } from "../components/HistoryAside";
import { RepoGone } from "../components/RepoGone";
import { fileLabel } from "../lib/changes";
import { plural, relativeTime } from "../lib/format";
import { api, errorMessage } from "../lib/ipc";
import type { Commit, CommitDetails, CommitFile } from "../model";
import { useRepos } from "../state/repos";
import "./Detail.css";

function Header({ commit, onEdit }: { commit: Commit; onEdit?: () => void }) {
  const [copied, setCopied] = useState(false);

  const copyHash = async () => {
    await navigator.clipboard.writeText(commit.sha);
    setCopied(true);
  };

  return (
    <header className="detail__header">
      <div className="selectable">
        <h1 className="detail__title">{commit.subject || "(no message)"}</h1>
        <p className="muted detail__meta">
          {commit.authorName} · {relativeTime(commit.authoredAt)} ·{" "}
          <span className="mono">{commit.short}</span> · {commit.pushed ? "pushed" : "not pushed"}
          {commit.parents.length > 1 && " · merge, compared with its first parent"}
        </p>
      </div>
      <div className="detail__actions">
        <button className="btn" onClick={() => void copyHash()}>
          {copied ? "Copied" : "Copy hash"}
        </button>
        <button className="btn btn--cta" disabled={!onEdit} onClick={onEdit}>
          Edit message
        </button>
      </div>
    </header>
  );
}

function Files({ repoId, sha, files }: { repoId: string; sha: string; files: CommitFile[] }) {
  const [path, setPath] = useState(files[0]?.path);
  const file = files.find((item) => item.path === path);

  return (
    <section className="files">
      <div className="files__side">
        <h2 className="section-label">{plural(files.length, "file")}</h2>
        <ul className="changed__list">
          {files.map((item) => (
            <li key={item.path}>
              <button
                className="changed__file"
                aria-pressed={item.path === path}
                title={fileLabel(item)}
                onClick={() => setPath(item.path)}
              >
                <FileStatusMark status={item.status} />
                <span className="mono">{fileLabel(item)}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div className="files__main">
        {file ? (
          <DiffPanel
            repoId={repoId}
            spec={{ kind: "commit", sha, path: file.path, oldPath: file.oldPath }}
          />
        ) : (
          <p className="diff__note muted">This commit changed no files.</p>
        )}
      </div>
    </section>
  );
}

export function CommitDetail({ repoId, sha }: { repoId: string; sha: string }) {
  const repo = useRepos((s) => s.repos.find((item) => item.id === repoId));
  const [details, setDetails] = useState<CommitDetails | null>(null);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState(false);

  // `ahead` changes after a push, which changes the pushed state.
  useEffect(() => {
    let current = true;
    api.getCommit(repoId, sha).then(
      (result) => current && setDetails(result),
      (reason) => current && setError(errorMessage(reason)),
    );
    return () => {
      current = false;
    };
  }, [repoId, sha, repo?.ahead]);

  if (!repo) return <RepoGone />;

  return (
    <>
      <HistoryAside repo={repo} selectedId={sha} />
      <div className="detail">
        <DetailNotices />
        {error ? (
          <div className="notice notice--error" role="alert">
            <span className="selectable">{error}</span>
          </div>
        ) : !details ? (
          <p className="muted" role="status">
            Reading the commit
          </p>
        ) : (
          <>
            <Header commit={details.commit} onEdit={editing ? undefined : () => setEditing(true)} />
            {editing ? (
              <EditMessage repo={repo} sha={sha} onClose={() => setEditing(false)} />
            ) : (
              details.commit.body && (
                <div className="detail__body selectable">{details.commit.body}</div>
              )
            )}
            <Files repoId={repoId} sha={sha} files={details.files} />
          </>
        )}
      </div>
    </>
  );
}
