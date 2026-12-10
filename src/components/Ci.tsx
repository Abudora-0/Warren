import { useEffect } from "react";
import { usableAccounts } from "../lib/accounts";
import { CI_LABEL, clock } from "../lib/ci";
import { relativeTime } from "../lib/format";
import type { CiState, Repo } from "../model";
import { api } from "../lib/ipc";
import { useAccounts } from "../state/accounts";
import { OPEN_MS, useCi } from "../state/ci";
import { useSettings } from "../state/settings";
import { useSync } from "../state/sync";
import { CiFailures } from "./CiFailures";
import "./Ci.css";

const BADGE: Partial<Record<CiState, string>> = {
  passing: "CI passed",
  failing: "CI failed",
  running: "CI running",
};

const PILL: Record<CiState, string> = {
  passing: "pill--ok",
  failing: "pill--danger",
  running: "",
  none: "pill--quiet",
  unavailable: "pill--quiet",
};

/** A commit's result in words, so it never rests on colour alone. */
export function CiBadge({ state }: { state: CiState }) {
  const label = BADGE[state];
  if (!label) return null;
  return <span className={`ci-badge ci-badge--${state}`}>{label}</span>;
}

/** The release chip for the header, when the repo has one. */
export function ReleaseChip({ repoId }: { repoId: string }) {
  const release = useCi((s) => s.reports[repoId]?.release);
  if (!release) return null;
  const title = release.publishedAt
    ? `Latest release, ${new Date(release.publishedAt).toLocaleDateString()}`
    : "Latest release";
  return (
    <span className="pill mono" title={title}>
      {release.tag}
      {release.prerelease && " (pre-release)"}
    </span>
  );
}

/** CI for the open repo: what it adds up to, what failed, and when it was last checked. */
export function CiRow({ repo }: { repo: Repo }) {
  const { reports, errors, limitedUntil, refresh } = useCi();
  const accounts = useAccounts((s) => s.accounts);
  const aliases = useAccounts((s) => s.aliases);
  const resolved = useSync((s) => s.resolved[repo.id]);
  const offline = useSettings((s) => s.settings.offline);
  const enabled = useSettings((s) => s.settings.ciStatus);
  const report = reports[repo.id];
  const host = repo.remote?.host ?? "";
  const holding = limitedUntil !== null && limitedUntil * 1000 > Date.now();
  const using = accounts.find((account) => account.id === resolved?.account);
  const canUse = usableAccounts(repo, accounts, aliases).length > 0;

  // The open repo is looked at often. Answers that did not change cost nothing.
  useEffect(() => {
    if (!resolved) return;
    void refresh(repo.id);
    const timer = setInterval(() => {
      if (!document.hidden) void refresh(repo.id);
    }, OPEN_MS);
    return () => clearInterval(timer);
  }, [repo.id, resolved?.account, repo.headSha, repo.ahead, offline, enabled, refresh]);

  if (!enabled || !host || !canUse) return null;

  if (!resolved) {
    return (
      <p className="muted ci__note">
        No account matches this repo's owner. Choose one above to see its checks and latest release.
      </p>
    );
  }

  return (
    <section className="ci" aria-label="Checks">
      <div className="ci__row">
        <span className={`pill ${report ? PILL[report.state] : "pill--quiet"}`}>
          {report ? `CI: ${CI_LABEL[report.state]}` : "CI: not checked yet"}
        </span>
        {report && (
          <span className="ci__summary selectable">
            {report.summary}
            <span className="muted"> · checked {relativeTime(report.checkedAt)}</span>
          </span>
        )}
        <span className="ci__buttons">
          <button
            className="btn"
            disabled={offline}
            title={offline ? "Working offline." : undefined}
            onClick={() => void refresh(repo.id)}
          >
            Check again
          </button>
          <button className="btn" onClick={() => void api.openCiPage(repo.id, "actions")}>
            Actions on GitHub
          </button>
          {report?.release && (
            <button className="btn" onClick={() => void api.openCiPage(repo.id, "releases")}>
              Releases
            </button>
          )}
        </span>
      </div>
      {report && report.failing.length > 0 && (
        <CiFailures
          key={report.sha}
          repoId={repo.id}
          checks={report.failing}
          onRerun={() => void refresh(repo.id)}
        />
      )}
      {using && (
        <p className="muted ci__note">Read as {using.login}.</p>
      )}
      {holding && (
        <p className="muted ci__note" role="status">
          GitHub is limiting requests, so Warren will ask again after {clock(limitedUntil)}.
        </p>
      )}
      {errors[repo.id] && !holding && (
        <p className="muted ci__note" role="status">
          Could not check just now. {errors[repo.id]}
        </p>
      )}
    </section>
  );
}
