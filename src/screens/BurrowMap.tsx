import { useState, type KeyboardEvent } from "react";
import { Notices } from "../components/Notices";
import { Segmented } from "../components/Segmented";
import { StatusDot } from "../components/StatusDot";
import { FetchAllNotice } from "../components/Sync";
import { clock, shownStatus } from "../lib/ci";
import { isActive, plural, relativeTime, repoNote } from "../lib/format";
import { groupByOwner } from "../lib/groups";
import { moveFocus } from "../lib/keys";
import type { CiReport, Repo, RepoStatus } from "../model";
import { useCi } from "../state/ci";
import { useRepos } from "../state/repos";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import { useSync } from "../state/sync";
import { Overview } from "./Overview";
import { Welcome } from "./Welcome";
import "./BurrowMap.css";

type View = "overview" | "map" | "list";
type Filter = "all" | "needsAttention" | "failed";

const VIEWS = [
  { value: "overview", label: "Overview" },
  { value: "map", label: "Map" },
  { value: "list", label: "List" },
] as const;

const FILTERS: { value: Filter; label: string }[] = [
  { value: "all", label: "All" },
  { value: "needsAttention", label: "Needs attention" },
  { value: "failed", label: "Failed" },
];

const LEGEND: { status: RepoStatus; label: string }[] = [
  { status: "inSync", label: "In sync" },
  { status: "needsAttention", label: "Needs attention" },
  { status: "failed", label: "Failed" },
  { status: "localOnly", label: "Local only" },
];

const ROW_SIZE = 4;

const VIEW_KEY = "warren.view";

const savedView = (): View =>
  VIEWS.find((view) => view.value === localStorage.getItem(VIEW_KEY))?.value ?? "overview";

/** What an empty filter means, when no search narrows it further. */
const EMPTY_FILTER = {
  needsAttention: {
    title: "Everything is tidy",
    note: "No repo has uncommitted or unpushed work.",
  },
  failed: { title: "Nothing has failed", note: "No repo has failing checks on GitHub." },
};

const NO_MATCH = { title: "Nothing down this tunnel", note: "No repo matches that search." };

type Reports = Record<string, CiReport>;

const matches = (repo: Repo, filter: Filter, reports: Reports) =>
  filter === "all" || shownStatus(repo, reports[repo.id]) === filter;

function chunk<T>(list: T[], size: number): T[][] {
  return Array.from({ length: Math.ceil(list.length / size) }, (_, i) =>
    list.slice(i * size, (i + 1) * size),
  );
}

interface ViewProps {
  list: Repo[];
  reports: Reports;
  onOpen: (repo: Repo) => void;
}

function MapView({ list, reports, onOpen }: ViewProps) {
  return (
    <div className="burrow-groups" onKeyDown={moveFocus(".chamber")}>
      {groupByOwner(list).map(({ key, title, host, members }) => (
        <section key={key} className="card burrow-group">
          <header className="burrow-group__header">
            <h2 className="card__title">
              {title}
              {host && <span className="mono muted burrow-group__host">{host}</span>}
            </h2>
            <span className="mono muted">{plural(members.length, "repo")}</span>
          </header>
          {chunk(members, ROW_SIZE).map((row) => (
            <ul key={row[0].id} className="tunnel">
              {row.map((repo) => {
                const status = shownStatus(repo, reports[repo.id]);
                return (
                  <li key={repo.id}>
                    <button className="chamber" title={repo.path} onClick={() => onOpen(repo)}>
                      <span className="chamber__slot" aria-hidden="true">
                        <span
                          className={`chamber__circle status-fill--${status}`}
                          data-active={isActive(repo)}
                        />
                      </span>
                      <span className="chamber__name">{repo.name}</span>
                      <span className={`chamber__note note--${status}`}>
                        {repoNote(repo, reports[repo.id])}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          ))}
        </section>
      ))}
    </div>
  );
}

function remoteLabel({ remote }: Repo): string {
  if (!remote) return "none";
  return remote.host ? remote.owner || remote.host : "local folder";
}

function ListView({ list, reports, onOpen }: ViewProps) {
  return (
    <div className="card repo-table">
      <table>
        <thead>
          <tr>
            <th>Repo</th>
            <th>Status</th>
            <th>Branch</th>
            <th>Remote</th>
            <th>Last commit</th>
          </tr>
        </thead>
        <tbody onKeyDown={moveFocus(".repo-table__name")}>
          {list.map((repo) => {
            const status = shownStatus(repo, reports[repo.id]);
            return (
              <tr key={repo.id} onClick={() => onOpen(repo)}>
                <td>
                  <button className="repo-table__name" title={repo.path}>
                    <StatusDot status={status} size={12} />
                    {repo.name}
                  </button>
                </td>
                <td className={`note--${status}`}>{repoNote(repo, reports[repo.id])}</td>
                <td className="mono">{repo.branch ?? (repo.detached ? "detached" : "unknown")}</td>
                <td className="mono">{remoteLabel(repo)}</td>
                <td className="muted">
                  {repo.lastCommitAt ? relativeTime(repo.lastCommitAt) : "never"}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

interface EmptyProps {
  filtered: boolean;
  filter: Filter;
  query: string;
  onReset: () => void;
}

function EmptyMap({ filtered, filter, query, onReset }: EmptyProps) {
  const { roots, scans, pickAndWatch, scan } = useRepos();

  if (filtered) {
    const { title, note } = query || filter === "all" ? NO_MATCH : EMPTY_FILTER[filter];
    return (
      <div className="card empty-state">
        <h2 className="card__title">{title}</h2>
        <p className="muted">{note}</p>
        <button className="btn" onClick={onReset}>
          Show all repos
        </button>
      </div>
    );
  }
  if (scans > 0) {
    return (
      <div className="card empty-state" role="status">
        <h2 className="card__title">Digging through your folders</h2>
        <p className="muted">Repos appear here as Warren finds them.</p>
      </div>
    );
  }
  return (
    <div className="card empty-state">
      <h2 className="card__title">{roots.length ? "No repos found" : "No folders watched yet"}</h2>
      <p className="muted">
        {roots.length
          ? "Warren found no git repos in your watched folders."
          : "Add the folder where you keep your projects."}
      </p>
      <div className="empty-state__actions">
        <button className="btn btn--primary" onClick={() => void pickAndWatch()}>
          Add a folder
        </button>
        {roots.length > 0 && (
          <button className="btn" onClick={() => void scan()}>
            Scan again
          </button>
        )}
      </div>
    </div>
  );
}

export function BurrowMap() {
  const go = useRouter((s) => s.go);
  const { repos, roots, scans, progress, scan, pickAndWatch } = useRepos();
  const fetching = useSync((s) => s.fetchingAll);
  const { fetchAll, cancelAll } = useSync.getState();
  const offline = useSettings((s) => s.settings.offline);
  const reports = useCi((s) => s.reports);
  const limitedUntil = useCi((s) => s.limitedUntil);
  const [view, setView] = useState<View>(savedView);
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");

  const needle = query.trim().toLowerCase();
  const visible = repos.filter(
    (repo) => matches(repo, filter, reports) && repo.name.toLowerCase().includes(needle),
  );
  const open = (repo: Repo) => go({ screen: "repo", repoId: repo.id });
  const reset = () => {
    setQuery("");
    setFilter("all");
  };
  const show = (next: View) => {
    localStorage.setItem(VIEW_KEY, next);
    setView(next);
  };
  const searchKeys = (event: KeyboardEvent) => {
    if (event.key === "Enter" && visible[0]) open(visible[0]);
    if (event.key === "ArrowDown") {
      event.preventDefault();
      document.querySelector<HTMLElement>(".repo-card, .chamber, .repo-table__name")?.focus();
    }
  };

  return (
    <div className="burrow">
      <header className="burrow__header">
        <div>
          <h1 className="page-title">Your repos</h1>
          <p className="muted burrow__count">
            {plural(repos.length, "repo")} in {plural(groupByOwner(repos).length, "place")}
            {scans > 0 ? (
              <span role="status">
                {" · Digging"}
                {progress && ` ${progress.done} of ${progress.found}`}
              </span>
            ) : (
              roots.length > 0 && (
                <>
                  {" · "}
                  <button className="link-btn" onClick={() => void scan()}>
                    Rescan
                  </button>
                </>
              )
            )}
          </p>
        </div>
        <div className="burrow__tools">
          <input
            id="repo-search"
            type="search"
            className="input burrow__search"
            aria-label="Search repos"
            placeholder="Search repos"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={searchKeys}
          />
          <Segmented label="View" options={VIEWS} value={view} onChange={show} />
          {fetching ? (
            <button className="btn" onClick={() => void cancelAll()}>
              Stop fetching
            </button>
          ) : (
            <button
              className="btn"
              disabled={offline}
              title={offline ? "Working offline." : "Fetch every repo that has a remote"}
              onClick={() => void fetchAll()}
            >
              Fetch all
            </button>
          )}
          <button
            className="btn btn--cta"
            title="Watch another folder of projects"
            onClick={() => void pickAndWatch()}
          >
            Add folder
          </button>
        </div>
      </header>

      <div className="burrow__filters" role="group" aria-label="Filter">
        {FILTERS.map(({ value, label }) => (
          <button
            key={value}
            className="pill"
            aria-pressed={filter === value}
            onClick={() => setFilter(value)}
          >
            {label} {repos.filter((repo) => matches(repo, value, reports)).length}
          </button>
        ))}
      </div>

      <Welcome />
      <Notices />
      <FetchAllNotice />
      {limitedUntil !== null && limitedUntil * 1000 > Date.now() && (
        <p className="muted" role="status">
          GitHub is limiting requests, so check results are paused until {clock(limitedUntil)}.
        </p>
      )}

      <div className="burrow__content">
        {visible.length === 0 ? (
          <EmptyMap filtered={repos.length > 0} filter={filter} query={needle} onReset={reset} />
        ) : view === "overview" ? (
          <Overview list={visible} reports={reports} onOpen={open} />
        ) : view === "map" ? (
          <MapView list={visible} reports={reports} onOpen={open} />
        ) : (
          <ListView list={visible} reports={reports} onOpen={open} />
        )}
      </div>

      <footer className="legend muted">
        {LEGEND.map(({ status, label }) => (
          <span key={status} className="legend__item">
            <StatusDot status={status} size={12} />
            {label}
          </span>
        ))}
        {view === "map" && (
          <span className="legend__hint">
            A circle is a repo, bigger if you worked on it lately. Tunnels join repos with one owner.
          </span>
        )}
      </footer>
    </div>
  );
}
