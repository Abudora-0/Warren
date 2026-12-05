import { DigInButton } from "../app/Sidebar";
import { StatusDot } from "../components/StatusDot";
import { plural, relativeTime, repoNote } from "../lib/format";
import type { Remote, Repo, RepoStatus } from "../model";
import { useRepos } from "../state/repos";
import { useRouter } from "../state/router";
import "./RepoDetail.css";

// Same colours as the dots on the map.
const PILL_CLASS: Record<RepoStatus, string> = {
  inSync: "pill--ok",
  needsAttention: "",
  failed: "pill--danger",
  localOnly: "pill--quiet",
};

function RepoList({ repos, currentId }: { repos: Repo[]; currentId?: string }) {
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
              title={repo.path}
              onClick={() => go({ screen: "repo", repoId: repo.id })}
            >
              <StatusDot status={repo.status} />
              <span className="repo-list__text">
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

function Facts({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="facts">
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt className="muted">{label}</dt>
          <dd className="selectable">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function RemoteFacts({ remote }: { remote: Remote }) {
  return (
    <Facts
      rows={[
        ["Name", remote.name],
        ["URL", remote.url],
        ...(remote.host
          ? ([
              ["Host", remote.host],
              ["Owner", remote.owner],
            ] as [string, string][])
          : []),
      ]}
    />
  );
}

function upstreamText(repo: Repo): string {
  if (!repo.upstream || repo.ahead === null) return "no upstream";
  return `${repo.upstream}: ${repo.ahead} ahead, ${repo.behind} behind`;
}

function Overview({ repo }: { repo: Repo }) {
  const { dirty } = repo;

  return (
    <div className="repo__body">
      {repo.problem && (
        <section className="notice notice--error" role="alert">
          <span className="selectable">{repo.problem}</span>
        </section>
      )}
      <div className="repo__cards">
        <section className="card card--raised">
          <h2 className="card__title">Working tree</h2>
          <Facts
            rows={[
              ["Changed", plural(dirty.files, "file")],
              ["Staged", String(dirty.staged)],
              ["Unstaged", String(dirty.unstaged)],
              ["Untracked", String(dirty.untracked)],
              ["Conflicted", String(dirty.conflicted)],
            ]}
          />
        </section>
        <section className="card card--raised">
          <h2 className="card__title">Branch</h2>
          <Facts
            rows={[
              ["Upstream", upstreamText(repo)],
              ["HEAD", repo.headSha?.slice(0, 7) ?? "no commits yet"],
              ["Last commit", repo.lastCommitAt ? relativeTime(repo.lastCommitAt) : "never"],
            ]}
          />
        </section>
        <section className="card card--raised repo__remotes">
          <h2 className="card__title">Remotes</h2>
          {repo.remote ? (
            [repo.remote, ...repo.otherRemotes].map((remote) => (
              <RemoteFacts key={remote.name} remote={remote} />
            ))
          ) : (
            <p className="muted">This repo lives only on this PC.</p>
          )}
        </section>
      </div>
      <p className="muted repo__soon">Commit history and committing arrive in the next phase.</p>
    </div>
  );
}

export function RepoDetail({ repoId }: { repoId: string }) {
  const go = useRouter((s) => s.go);
  const repos = useRepos((s) => s.repos);
  const repo = repos.find((item) => item.id === repoId);

  return (
    <>
      <RepoList repos={repos} currentId={repo?.id} />
      <div className="repo">
        {repo ? (
          <>
            <header className="repo__header">
              <div className="repo__heading">
                <h1 className="page-title">{repo.name}</h1>
                <p className="mono muted selectable">{repo.path}</p>
              </div>
              <div className="repo__chips">
                <span className="pill mono">
                  {repo.branch ?? (repo.detached ? "detached" : "unknown")}
                </span>
                <span className={`pill ${PILL_CLASS[repo.status]}`}>
                  {repoNote(repo)}
                </span>
              </div>
            </header>
            <Overview repo={repo} />
          </>
        ) : (
          <div className="repo__body">
            <div className="card empty-state">
              <h2 className="card__title">
                {repos.length ? "Pick a repo" : "No repos in the burrow yet"}
              </h2>
              <p className="muted">
                {repos.length
                  ? "Choose one from the list to see how it is doing."
                  : "Add a folder from the burrow map and Warren will find them."}
              </p>
              <button className="btn" onClick={() => go({ screen: "map" })}>
                Back to burrow map
              </button>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
