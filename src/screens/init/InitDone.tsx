import { useState } from "react";
import { IdentityForm } from "../../components/IdentityForm";
import type { InitReport } from "../../model";
import { digIn, useInit } from "../../state/init";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

const STATE_LABEL = { done: "Done", failed: "Failed", pending: "Not run" } as const;

function Steps({ report }: { report: InitReport }) {
  return (
    <ol className="card card--raised done-steps">
      {report.steps.map((step, index) => {
        const last = index === report.steps.length - 1;
        return (
          <li key={step.command} data-state={step.state}>
            <span
              className="done-steps__node"
              data-last={last}
              role="img"
              aria-label={STATE_LABEL[step.state]}
            />
            <span className="done-steps__title">{step.title}</span>
            <span className="mono muted selectable">
              {step.command}
              {last && report.commit && ` (${report.commit})`}
            </span>
          </li>
        );
      })}
    </ol>
  );
}

function ConfirmRemove({ onKeep }: { onKeep: () => void }) {
  const { busy, removeGit } = useInit();

  return (
    <div className="notice notice--error init__confirm" role="alertdialog" aria-label="Remove .git">
      <span>Delete the .git folder Warren just made? Your files stay where they are.</span>
      <button className="btn" onClick={onKeep}>
        Keep it
      </button>
      <button className="btn btn--primary" disabled={busy} onClick={() => void removeGit()}>
        Yes, remove it
      </button>
    </div>
  );
}

export function InitDone() {
  const go = useRouter((s) => s.go);
  const { check, options, report, removed, busy, error, publishAfter, run, retry } = useInit();
  const [askIdentity, setAskIdentity] = useState(true);
  const [confirming, setConfirming] = useState(false);

  if (!check || !report) {
    return (
      <InitLayout step={1}>
        <button className="btn btn--cta btn--lg" onClick={digIn}>
          Choose a folder
        </button>
      </InitLayout>
    );
  }

  const { repoId, commit } = report;
  const needsIdentity = report.identityMissing && !removed && askIdentity;
  return (
    <InitLayout step={3}>
      <header className="init__intro">
        <h1>{commit ? `${check.name} is now a repo.` : "Warren stopped partway."}</h1>
        <p className="muted">
          {commit
            ? `Initialised on ${options.branch} with one commit.${repoId ? " It is in your list of repos." : ""}`
            : "The steps already done are still in place. Nothing was undone."}
        </p>
      </header>
      {/* The identity form explains itself, so it replaces that error. */}
      {(error || (report.error && !needsIdentity)) && (
        <div className="notice notice--error init__error" role="alert">
          <span className="notice__long selectable">{error ?? report.error}</span>
        </div>
      )}
      {needsIdentity && (
        <div className="card card--raised init__identity">
          <IdentityForm
            busy={busy}
            submitLabel="Save and finish"
            onSave={(identity) => void run(identity)}
            onCancel={() => setAskIdentity(false)}
          />
        </div>
      )}
      {removed && (
        <p className="notice" role="status">
          The .git folder is gone. Any .gitignore or README written above is still there.
        </p>
      )}
      <Steps report={report} />
      {confirming && report.removable && <ConfirmRemove onKeep={() => setConfirming(false)} />}
      <div className="init__actions">
        {commit ? (
          <>
            {repoId && publishAfter && (
              <button
                className="btn btn--cta btn--lg"
                onClick={() => go({ screen: "publish", repoId })}
              >
                Publish {check.name} to GitHub
              </button>
            )}
            {repoId && (
              <button
                className={publishAfter ? "btn btn--lg" : "btn btn--primary btn--lg"}
                onClick={() => go({ screen: "repo", repoId })}
              >
                Open {check.name}
              </button>
            )}
            <button className="btn btn--lg" onClick={() => go({ screen: "map" })}>
              Show all repos
            </button>
            <button className="btn btn--cta btn--lg" onClick={digIn}>
              Init another folder
            </button>
          </>
        ) : (
          <>
            <button className="btn btn--primary btn--lg" disabled={busy} onClick={() => void retry()}>
              {removed ? "Start again" : "Try again"}
            </button>
            {report.removable && !confirming && (
              <button className="btn btn--lg" onClick={() => setConfirming(true)}>
                Remove .git
              </button>
            )}
            <button className="btn btn--lg" onClick={() => go({ screen: "map" })}>
              Show all repos
            </button>
          </>
        )}
      </div>
    </InitLayout>
  );
}
