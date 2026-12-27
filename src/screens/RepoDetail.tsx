import { BackButton } from "../components/BackButton";
import { ChangedFiles } from "../components/ChangedFiles";
import { CommitBox } from "../components/CommitBox";
import { DetailNotices } from "../components/DetailNotices";
import { History } from "../components/History";
import { RepoList } from "../components/RepoList";
import { CiRow, ReleaseChip } from "../components/Ci";
import { SyncBar } from "../components/Sync";
import { shownStatus } from "../lib/ci";
import { plural, repoNote } from "../lib/format";
import { UNCOMMITTED } from "../lib/timeline";
import type { Repo, RepoStatus } from "../model";
import { useCi } from "../state/ci";
import { useDetail } from "../state/detail";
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

function tracking(repo: Repo): string {
  if (!repo.remote) return "Lives only on this PC";
  const remotes = [repo.remote, ...repo.otherRemotes]
    .map((remote) => `${remote.name}: ${remote.url}`)
    .join("   ");
  if (!repo.upstream || repo.ahead === null) return `No upstream · ${remotes}`;
  return `${repo.ahead} ahead, ${repo.behind} behind ${repo.upstream} · ${remotes}`;
}

function Header({ repo }: { repo: Repo }) {
  const report = useCi((s) => s.reports[repo.id]);
  return (
    <header className="repo__header">
      <div className="repo__heading">
        <BackButton />
        <div className="selectable">
          <h1 className="page-title">{repo.name}</h1>
          <p className="mono muted">{repo.path}</p>
          <p className="mono muted">{tracking(repo)}</p>
        </div>
      </div>
      <div className="repo__chips">
        <span className="pill mono">{repo.branch ?? (repo.detached ? "detached" : "unknown")}</span>
        <ReleaseChip repoId={repo.id} />
        <span className={`pill ${PILL_CLASS[shownStatus(repo, report)]}`}>
          {repoNote(repo, report)}
        </span>
      </div>
    </header>
  );
}

function ChangesCard({ repo }: { repo: Repo }) {
  const go = useRouter((s) => s.go);
  const changes = useDetail((s) => s.changes);
  const unread = useDetail((s) => s.changesError !== null);

  return (
    <section className="card card--raised repo__changes">
      <header>
        <h2 className="card__title">Changes</h2>
        {changes && <span className="mono muted">{plural(changes.files.length, "file")}</span>}
      </header>
      {!changes ? (
        <p className="muted" role="status">
          {unread ? "The changes could not be read." : "Looking for changes"}
        </p>
      ) : changes.files.length === 0 ? (
        <p className="muted">Nothing to commit. Everything is saved in git.</p>
      ) : (
        <>
          <ChangedFiles
            files={changes.files}
            onSelect={(file) => go({ screen: "changes", repoId: repo.id, path: file.path })}
          />
          <CommitBox key={repo.id} changes={changes} />
        </>
      )}
    </section>
  );
}

export function RepoDetail({ repoId }: { repoId: string }) {
  const go = useRouter((s) => s.go);
  const repos = useRepos((s) => s.repos);
  const repo = repos.find((item) => item.id === repoId);
  const dirty = useDetail((s) => (s.changes?.files.length ?? 0) > 0);

  return (
    <>
      <RepoList repos={repos} currentId={repo?.id} />
      <div className="repo">
        {repo ? (
          <>
            <Header repo={repo} />
            <div className="repo__body">
              {repo.problem && (
                <div className="notice notice--error" role="alert">
                  <span className="selectable">{repo.problem}</span>
                </div>
              )}
              <SyncBar repo={repo} />
              <CiRow repo={repo} />
              {!repo.remote && repo.headSha && !repo.detached && (
                <div className="sync__row">
                  <button
                    className="btn btn--cta"
                    onClick={() => go({ screen: "publish", repoId: repo.id })}
                  >
                    Publish to GitHub
                  </button>
                  <p className="muted sync__state">This repo lives only on this PC.</p>
                </div>
              )}
              <DetailNotices />
              <div className="repo__columns">
                <section className="repo__history">
                  <h2 className="section-label">History</h2>
                  <History repo={repo} selectedId={dirty ? UNCOMMITTED : undefined} />
                </section>
                <ChangesCard repo={repo} />
              </div>
            </div>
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
                  : "Add a folder under Repos and Warren will find them."}
              </p>
              <button className="btn" onClick={() => go({ screen: "map" })}>
                Show all repos
              </button>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
