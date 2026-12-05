import { useState } from "react";
import { DigInButton } from "../app/Sidebar";
import { FileStatusMark } from "../components/FileStatus";
import { StatusDot } from "../components/StatusDot";
import { Timeline, type TimelineItem } from "../components/Timeline";
import { dirtyCount, plural, repoNote } from "../lib/format";
import { commitItems } from "../lib/timeline";
import { changedFiles, commits, repos } from "../mock/data";
import { useRouter } from "../state/router";
import "./RepoDetail.css";

function RepoList({ currentId }: { currentId: string }) {
  const go = useRouter((s) => s.go);

  return (
    <aside className="repo-list">
      <header className="repo-list__header">
        <h2>Repos</h2>
        <span className="mono muted">{repos.length} found</span>
      </header>
      <ul className="repo-list__items">
        {repos.map((repo) => (
          <li key={repo.id}>
            <button
              className="repo-list__item"
              aria-current={repo.id === currentId ? "page" : undefined}
              onClick={() => go({ screen: "repo", repoId: repo.id })}
            >
              <StatusDot status={repo.status} />
              <span>
                <span className="repo-list__name">{repo.name}</span>
                <span className={`repo-list__note note-text--${repo.status}`}>{repoNote(repo)}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
      <DigInButton />
    </aside>
  );
}

function ChangesCard({ count }: { count: number }) {
  const [message, setMessage] = useState("");
  const files = changedFiles.slice(0, count);

  if (files.length === 0) {
    return (
      <section className="card card--raised changes">
        <h2 className="changes__title">Changes</h2>
        <p className="muted">Nothing to commit. This tunnel is tidy.</p>
      </section>
    );
  }

  return (
    <form
      className="card card--raised changes"
      // Committing is wired up with the git layer.
      onSubmit={(e) => e.preventDefault()}
    >
      <header className="changes__header">
        <h2 className="changes__title">Changes</h2>
        <span className="mono muted">{plural(files.length, "file")}</span>
      </header>
      <ul className="changes__files">
        {files.map((file) => (
          <li key={file.path}>
            <FileStatusMark status={file.status} />
            <span className="mono changes__path">{file.path}</span>
          </li>
        ))}
      </ul>
      <input
        className="input"
        aria-label="Commit message"
        placeholder="Describe this change"
        value={message}
        onChange={(e) => setMessage(e.target.value)}
      />
      <button className="btn btn--primary" disabled={!message.trim()}>
        Commit {plural(files.length, "file")}
      </button>
    </form>
  );
}

export function RepoDetail({ repoId }: { repoId: string }) {
  const go = useRouter((s) => s.go);
  const repo = repos.find((item) => item.id === repoId) ?? repos[0];
  const dirty = dirtyCount(repo);

  const uncommitted: TimelineItem = {
    id: "uncommitted",
    title: "Uncommitted changes",
    meta: `${plural(dirty, "file")} changed`,
    kind: "uncommitted",
  };
  const items = [...(dirty ? [uncommitted] : []), ...commitItems(commits, repo.headSha)];

  return (
    <>
      <RepoList currentId={repo.id} />
      <div className="repo">
        <header className="repo__header">
          <div>
            <h1 className="page-title">{repo.name}</h1>
            <p className="mono muted selectable">{repo.path}</p>
          </div>
          <div className="repo__chips">
            <span className="pill mono">{repo.branch ?? "detached"}</span>
            <span className={`pill ${repo.status === "failed" ? "pill--danger" : "pill--ok"}`}>
              {repoNote(repo)}
            </span>
          </div>
        </header>
        <div className="repo__body">
          <section className="repo__history">
            <h2 className="section-label">History</h2>
            <Timeline
              items={items}
              onSelect={(item) => {
                if (item.kind !== "uncommitted") {
                  go({ screen: "commit", repoId: repo.id, sha: item.id });
                }
              }}
            />
          </section>
          <ChangesCard count={dirty} />
        </div>
      </div>
    </>
  );
}
