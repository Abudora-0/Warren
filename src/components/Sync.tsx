import { accountNote, AUTO, OWN, usableAccounts } from "../lib/accounts";
import { relativeTime } from "../lib/format";
import type { Repo } from "../model";
import { useAccounts } from "../state/accounts";
import { useSettings } from "../state/settings";
import { DOING, DONE, useSync } from "../state/sync";
import { Segmented } from "./Segmented";
import "./Sync.css";

/** Fetch, pull and push for the open repo. */
export function SyncBar({ repo }: { repo: Repo }) {
  const { running, failures, done, repoAccounts, resolved, run, cancel, dismiss, chooseAccount } =
    useSync();
  const accounts = useAccounts((s) => s.accounts);
  const aliases = useAccounts((s) => s.aliases);
  const offline = useSettings((s) => s.settings.offline);

  const remote = repo.remote;
  if (!remote) return null;

  const action = running[repo.id];
  const failure = failures[repo.id];
  const last = done[repo.id];
  // A folder on disk never leaves the PC, so the offline switch does not apply.
  const blocked = offline && remote.host !== "";
  const idle = !action && !blocked;

  const usable = usableAccounts(repo, accounts, aliases);
  const stored = repoAccounts[repo.id];
  const chosen = stored === OWN ? OWN : usable.some((a) => a.id === stored) ? stored : AUTO;
  const found = resolved[repo.id];
  const using = accounts.find((account) => account.id === found?.account);
  const options = [
    {
      value: AUTO,
      label: using && found?.how !== "chosen" ? `Automatic (${using.login})` : "Automatic",
    },
    { value: OWN, label: "Git's own" },
    ...usable.map((account) => ({ value: account.id, label: account.login })),
  ];

  const behind = repo.behind ?? 0;
  const ahead = repo.ahead ?? 0;

  return (
    <div className="sync">
      <div className="sync__row">
        <div className="sync__buttons">
          <button className="btn" disabled={!idle} onClick={() => void run(repo.id, "fetch")}>
            Fetch
          </button>
          <button
            className={behind > 0 ? "btn btn--cta" : "btn"}
            disabled={!idle || !repo.upstream}
            title={repo.upstream ? undefined : "This branch has no upstream yet."}
            onClick={() => void run(repo.id, "pull")}
          >
            Pull{behind > 0 && <span className="mono sync__count">{behind}</span>}
          </button>
          <button
            className={ahead > 0 && behind === 0 ? "btn btn--cta" : "btn"}
            disabled={!idle || !repo.branch}
            title={repo.branch ? undefined : "Pushing needs a branch."}
            onClick={() => void run(repo.id, "push")}
          >
            Push{ahead > 0 && <span className="mono sync__count">{ahead}</span>}
          </button>
        </div>

        <p className="muted sync__state" role="status">
          {action ? (
            <>
              {DOING[action]} {remote.name}
              {" · "}
              <button className="link-btn" onClick={() => void cancel(repo.id)}>
                Cancel
              </button>
            </>
          ) : blocked ? (
            "Working offline. Turn that off in Settings to sync."
          ) : last ? (
            `${DONE[last.action]} ${relativeTime(last.at)}`
          ) : null}
        </p>

        {usable.length > 0 && (
          <div className="sync__account">
            <span className="muted">Account</span>
            <Segmented
              label="Account"
              options={options}
              value={chosen}
              onChange={(value) => void chooseAccount(repo.id, value === AUTO ? null : value)}
            />
          </div>
        )}
      </div>

      {usable.length > 0 && (
        <p className="muted sync__hint">{accountNote(repo, using, found?.how, chosen)}</p>
      )}

      {failure && (
        <div className="notice notice--error" role="alert">
          <span className="notice__long selectable">{failure}</span>
          <button className="link-btn" onClick={() => dismiss(repo.id)}>
            Dismiss
          </button>
        </div>
      )}
    </div>
  );
}

/** What "Fetch all" did, until it is dismissed. */
export function FetchAllNotice() {
  const { fetchAllResult: result, fetchAllError: error, dismissFetchAll } = useSync();

  if (error) {
    return (
      <div className="notice notice--error" role="alert">
        <span className="selectable">{error}</span>
        <button className="link-btn" onClick={dismissFetchAll}>
          Dismiss
        </button>
      </div>
    );
  }
  if (!result) return null;

  const failed = result.failed.length;
  const summary = [
    result.stopped ? "Stopped" : "Fetched",
    `${result.fetched} ${result.fetched === 1 ? "repo" : "repos"}`,
    failed > 0 && `${failed} could not be reached`,
    result.skipped > 0 && `${result.skipped} already busy`,
  ]
    .filter(Boolean)
    .join(", ");

  return (
    <div className={failed > 0 ? "notice notice--error" : "notice"} role={failed > 0 ? "alert" : "status"}>
      <span className="selectable">
        {summary}.
        {result.failed.map((item) => (
          <span key={item.repoId} className="sync__failed">
            {item.name}: {item.message}
          </span>
        ))}
      </span>
      <button className="link-btn" onClick={dismissFetchAll}>
        Dismiss
      </button>
    </div>
  );
}
