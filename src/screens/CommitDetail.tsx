import { useState } from "react";
import { DiffView } from "../components/DiffView";
import { FileStatusMark } from "../components/FileStatus";
import { Timeline } from "../components/Timeline";
import { TrailerEditor } from "../components/TrailerEditor";
import { plural, relativeTime } from "../lib/format";
import { commitItems } from "../lib/timeline";
import { commitFiles, commits, diffs, repos } from "../mock/data";
import { isTrailer, stripTrailers } from "../mock/trailers";
import type { Commit } from "../model";
import { useRouter } from "../state/router";
import "./CommitDetail.css";

const fullMessage = ({ subject, body }: Commit) => (body ? `${subject}\n\n${body}` : subject);

function MessagePanel({ commit }: { commit: Commit }) {
  const [message, setMessage] = useState(() => fullMessage(commit));
  const flagged = message.split("\n").filter(isTrailer).length;

  return (
    <section className="card card--raised message-panel">
      <header className="message-panel__header">
        <h2 className="card__title">Edit message</h2>
        {flagged > 0 && (
          <span className="pill pill--danger">{plural(flagged, "AI trailer line")} found</span>
        )}
      </header>
      <TrailerEditor value={message} isTrailer={isTrailer} onChange={setMessage} />
      <footer className="message-panel__footer">
        <p className="muted">
          {commit.pushed
            ? "This commit is already pushed. Rewording it rewrites shared history."
            : "This commit is not pushed yet, so rewording is safe. Warren saves a backup ref first and you can undo it."}
        </p>
        <button
          className="btn"
          disabled={flagged === 0}
          onClick={() => setMessage(stripTrailers(message))}
        >
          Strip trailers
        </button>
        {/* Saving is wired up with message rewriting. */}
        <button className="btn btn--primary" disabled={message === fullMessage(commit)}>
          Save message
        </button>
      </footer>
    </section>
  );
}

export function CommitDetail({ repoId, sha }: { repoId: string; sha: string }) {
  const go = useRouter((s) => s.go);
  const repo = repos.find((item) => item.id === repoId) ?? repos[0];
  const commit = commits.find((item) => item.sha === sha) ?? commits[0];
  const [editing, setEditing] = useState(() => commit.body.split("\n").some(isTrailer));
  const [copied, setCopied] = useState(false);
  const [path, setPath] = useState(commitFiles[0].path);

  const copyHash = async () => {
    await navigator.clipboard.writeText(commit.sha);
    setCopied(true);
  };

  return (
    <>
      <aside className="commit-history">
        <h2 className="section-label">History</h2>
        <Timeline
          items={commitItems(commits, repo.headSha)}
          selectedId={commit.sha}
          onSelect={(item) => go({ screen: "commit", repoId: repo.id, sha: item.id })}
        />
      </aside>
      <div className="commit">
        <header className="commit__header">
          <div className="selectable">
            <h1 className="commit__title">{commit.subject}</h1>
            <p className="muted commit__meta">
              {commit.authorName} · {relativeTime(commit.authoredAt)} ·{" "}
              <span className="mono">{commit.short}</span>
            </p>
          </div>
          <div className="commit__actions">
            <button className="btn" onClick={copyHash}>
              {copied ? "Copied" : "Copy hash"}
            </button>
            <button
              className="btn btn--cta"
              aria-expanded={editing}
              onClick={() => setEditing(!editing)}
            >
              Edit message
            </button>
          </div>
        </header>
        {editing && <MessagePanel commit={commit} />}
        <section className="commit-files">
          <div className="commit-files__list">
            <h2 className="section-label">{plural(commitFiles.length, "file")}</h2>
            <ul>
              {commitFiles.map((file) => (
                <li key={file.path}>
                  <button aria-pressed={file.path === path} onClick={() => setPath(file.path)}>
                    <FileStatusMark status={file.status} />
                    <span className="mono">{file.path}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
          <DiffView hunks={diffs[path] ?? []} />
        </section>
      </div>
    </>
  );
}
