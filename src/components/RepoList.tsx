import { DigInButton } from "../app/Sidebar";
import { shownStatus } from "../lib/ci";
import { repoNote } from "../lib/format";
import { moveFocus } from "../lib/keys";
import type { Repo } from "../model";
import { useCi } from "../state/ci";
import { useRouter } from "../state/router";
import { StatusDot } from "./StatusDot";
import "./RepoList.css";

export function RepoList({ repos, currentId }: { repos: Repo[]; currentId?: string }) {
  const go = useRouter((s) => s.go);
  const reports = useCi((s) => s.reports);

  return (
    <aside className="repo-list">
      <header className="repo-list__header">
        <h2>Repos</h2>
        <span className="mono muted">{repos.length} found</span>
      </header>
      <ul className="repo-list__items" onKeyDown={moveFocus(".repo-list__item")}>
        {repos.map((repo) => {
          const status = shownStatus(repo, reports[repo.id]);
          return (
            <li key={repo.id}>
              <button
                className="repo-list__item"
                aria-current={repo.id === currentId ? "page" : undefined}
                title={repo.path}
                onClick={() => go({ screen: "repo", repoId: repo.id })}
              >
                <StatusDot status={status} />
                <span className="repo-list__text">
                  <span className="repo-list__name">{repo.name}</span>
                  <span className={`repo-list__note note-text--${status}`}>
                    {repoNote(repo, reports[repo.id])}
                  </span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
      <DigInButton />
    </aside>
  );
}
