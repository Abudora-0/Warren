import { useEffect } from "react";
import { BackButton } from "../components/BackButton";
import { Segmented } from "../components/Segmented";
import { fileSize, plural } from "../lib/format";
import { useAccounts } from "../state/accounts";
import { usePublish } from "../state/publish";
import { useRepos } from "../state/repos";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import { useSync } from "../state/sync";
import "./init/Init.css";
import "./Publish.css";

/** Waits for typing to pause before asking again. */
const PLAN_DELAY = 250;

const VISIBILITY = [
  { value: "private", label: "Private" },
  { value: "public", label: "Public" },
] as const;

function Commands() {
  const { plan, planError } = usePublish();

  return (
    <section className="card card--raised commands">
      <h2 className="card__title">What Warren will run</h2>
      {plan && plan.steps.length > 0 ? (
        <ol className="selectable">
          {plan.steps.map((step, index) => (
            <li key={step} className="mono">
              <span className="commands__number">{index + 1}</span>
              {step}
            </li>
          ))}
        </ol>
      ) : (
        !planError && <p className="muted">Pick an account and a name to see the steps.</p>
      )}
      {planError && (
        <p className="init__problem selectable" role="alert">
          {planError}
        </p>
      )}
      <p className="commands__note muted">
        This sends the repo's commits, name and description to GitHub. Nothing is ever deleted.
      </p>
    </section>
  );
}

function Done({ repoId, name }: { repoId: string; name: string }) {
  const go = useRouter((s) => s.go);
  const { report, retryPush } = usePublish();
  const retrying = useSync((s) => Boolean(s.running[repoId]));
  if (!report) return null;

  return (
    <div className="init">
      <header className="init__intro">
        <h1>{report.pushed ? `${name} is on GitHub.` : `${name} was created on GitHub.`}</h1>
        <p className="muted selectable mono">{report.url}</p>
      </header>
      {!report.pushed && (
        <div className="notice notice--error" role="alert">
          <span className="notice__long selectable">
            The repo exists, but sending your commits failed: {report.error}
          </span>
        </div>
      )}
      <div className="init__actions">
        {!report.pushed && (
          <button className="btn btn--cta btn--lg" disabled={retrying} onClick={() => void retryPush()}>
            {retrying ? "Pushing" : "Retry push"}
          </button>
        )}
        <button
          className={report.pushed ? "btn btn--primary btn--lg" : "btn btn--lg"}
          onClick={() => go({ screen: "repo", repoId })}
        >
          Open {name}
        </button>
      </div>
    </div>
  );
}

export function Publish({ repoId }: { repoId: string }) {
  const go = useRouter((s) => s.go);
  const repo = useRepos((s) => s.repos.find((item) => item.id === repoId));
  const accounts = useAccounts((s) => s.accounts);
  const offline = useSettings((s) => s.settings.offline);
  const store = usePublish();
  const { request, plan, orgs, orgsError, acknowledged, busy, error, report } = store;

  useEffect(() => {
    store.open(repoId);
    void store.loadOrgs();
    // Starting over for a repo is the point of this effect.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repoId]);

  const { loadPlan } = store;
  useEffect(() => {
    const timer = setTimeout(() => void loadPlan(), PLAN_DELAY);
    return () => clearTimeout(timer);
  }, [request, repoId, loadPlan]);

  if (!repo) {
    return (
      <div className="init">
        <div className="card empty-state">
          <h2 className="card__title">That repo is gone</h2>
          <button className="btn" onClick={() => go({ screen: "map" })}>
            Show all repos
          </button>
        </div>
      </div>
    );
  }
  if (report) return <Done repoId={repoId} name={request.name || repo.name} />;

  const account = accounts.find((item) => item.id === request.account);
  const secrets = plan?.secrets ?? [];
  const large = plan?.large ?? [];
  const needsCare = !request.private || secrets.length > 0;
  const blocked =
    busy ||
    offline ||
    !account ||
    !plan ||
    large.length > 0 ||
    Boolean(plan.nameProblem) ||
    !request.name ||
    (needsCare && !acknowledged);

  return (
    <div className="init">
      <BackButton />
      <header className="init__intro">
        <h1>Publish {repo.name} to GitHub</h1>
        <p className="muted">Creates a repo on GitHub, adds it as origin and sends your commits.</p>
      </header>
      {accounts.length === 0 ? (
        <div className="card card--raised publish__signin">
          <p>Sign in to GitHub first, then come back.</p>
          <button className="btn btn--cta" onClick={() => go({ screen: "settings" })}>
            Open Settings
          </button>
        </div>
      ) : (
        <div className="init__columns init__columns--wide">
          <form
            className="init-form"
            onSubmit={(e) => {
              e.preventDefault();
              void store.publish();
            }}
          >
            {accounts.length > 1 && (
              <div className="field">
                <span className="field__label">Account</span>
                <Segmented
                  label="Account"
                  options={accounts.map((item) => ({ value: item.id, label: item.login }))}
                  value={request.account}
                  onChange={(value) => store.update({ account: value })}
                />
              </div>
            )}
            <div className="field">
              <span className="field__label">Owner</span>
              <Segmented
                label="Owner"
                options={[
                  { value: "", label: account?.login ?? "You" },
                  ...orgs.map((org) => ({ value: org, label: org })),
                ]}
                value={request.owner ?? ""}
                onChange={(value) => store.update({ owner: value || null })}
              />
              {orgsError && <span className="muted publish__note">Could not read your organisations.</span>}
            </div>
            <label className="field">
              <span className="field__label">Repo name</span>
              <input
                className="input"
                value={request.name}
                onChange={(e) => store.update({ name: e.target.value.trim() })}
              />
              {plan?.nameProblem && <span className="init__problem">{plan.nameProblem}</span>}
            </label>
            <label className="field">
              <span className="field__label">Description (optional)</span>
              <input
                className="input"
                value={request.description}
                onChange={(e) => store.update({ description: e.target.value })}
              />
            </label>
            <div className="field">
              <span className="field__label">Who can see it</span>
              <Segmented
                label="Who can see it"
                options={VISIBILITY}
                value={request.private ? "private" : "public"}
                onChange={(value) => store.update({ private: value === "private" })}
              />
            </div>

            {plan && (
              <p className="notice" role="status">
                {plural(plan.commits, "commit")} on {plan.branch} will be sent, with the whole history.
              </p>
            )}
            {large.map((file) => (
              <p key={file.path} className="notice notice--error selectable" role="alert">
                {file.path} is {fileSize(file.bytes)}. GitHub refuses files over 100 MB, so the push
                would fail. Remove it from the history first.
              </p>
            ))}
            {secrets.length > 0 && (
              <p className="notice notice--error selectable" role="alert">
                These files look like they hold passwords or keys, and they are in the history:{" "}
                {secrets.join(", ")}. Deleting a file later does not remove it from the history.
              </p>
            )}
            {!request.private && (
              <p className="notice notice--error" role="alert">
                Public means anyone on the internet can read every file and every commit.
              </p>
            )}
            {needsCare && (
              <label className="field__check">
                <input
                  type="checkbox"
                  className="check"
                  checked={acknowledged}
                  onChange={(e) => store.setAcknowledged(e.target.checked)}
                />
                {secrets.length > 0
                  ? "I have checked, and these are safe to publish"
                  : "I understand this repo will be public"}
              </label>
            )}
            {offline && (
              <p className="notice" role="status">
                Working offline. Turn that off in Settings to publish.
              </p>
            )}
            {error && (
              <p className="notice notice--error selectable" role="alert">
                {error}
              </p>
            )}
            <div className="init__actions">
              <button
                type="button"
                className="btn btn--lg"
                onClick={() => go({ screen: "repo", repoId })}
              >
                Back
              </button>
              <button className="btn btn--cta btn--lg" disabled={blocked}>
                {busy ? "Publishing" : "Publish"}
              </button>
            </div>
          </form>
          <Commands />
        </div>
      )}
    </div>
  );
}
