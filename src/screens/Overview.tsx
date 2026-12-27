import { StatusDot } from "../components/StatusDot";
import { shownStatus } from "../lib/ci";
import { relativeTime } from "../lib/format";
import { moveFocus } from "../lib/keys";
import { nextStep, type StepGroup } from "../lib/nextStep";
import type { CiReport, Repo } from "../model";
import "./Overview.css";

const GROUPS: { key: StepGroup; title: string }[] = [
  { key: "todo", title: "Waiting for you" },
  { key: "done", title: "Up to date" },
  { key: "local", title: "Only on this PC" },
];

function about(repo: Repo): string {
  return [
    repo.branch,
    repo.remote?.owner,
    repo.lastCommitAt ? relativeTime(repo.lastCommitAt) : null,
  ]
    .filter(Boolean)
    .join(" · ");
}

interface Props {
  list: Repo[];
  reports: Record<string, CiReport>;
  onOpen: (repo: Repo) => void;
}

/** Every repo as a card that says what it needs, sorted by whether it needs anything. */
export function Overview({ list, reports, onOpen }: Props) {
  const cards = list.map((repo) => ({
    repo,
    status: shownStatus(repo, reports[repo.id]),
    ...nextStep(repo, reports[repo.id]),
  }));

  return (
    <div className="overview" onKeyDown={moveFocus(".repo-card")}>
      {GROUPS.map(({ key, title }) => {
        const members = cards
          .filter((card) => card.group === key)
          .sort((a, b) => Number(b.status === "failed") - Number(a.status === "failed"));
        if (members.length === 0) return null;
        return (
          <section key={key}>
            <h2 className="section-label">
              {title} · {members.length}
            </h2>
            <ul className="overview__grid">
              {members.map(({ repo, status, what, action }) => (
                <li key={repo.id}>
                  <button className="repo-card" title={repo.path} onClick={() => onOpen(repo)}>
                    <span className="repo-card__name">
                      <StatusDot status={status} size={14} />
                      {repo.name}
                    </span>
                    <span className="repo-card__what">{what}</span>
                    <span className="repo-card__about mono muted">{about(repo)}</span>
                    <span className="repo-card__action">{action} →</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
