import { DigInButton } from "../../app/Sidebar";
import { initTarget } from "../../mock/data";
import { initSteps, useInit } from "../../state/init";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

export function InitDone() {
  const go = useRouter((s) => s.go);
  const options = useInit();
  const steps = initSteps(options);

  return (
    <InitLayout step={3}>
      <header className="init__intro">
        <h1>{initTarget.name} is now a repo.</h1>
        <p className="muted">Initialised on {options.branch} with one commit. It is in your burrow map.</p>
      </header>
      <ol className="card card--raised done-steps">
        {steps.map((step, index) => (
          <li key={step.command}>
            <span className="done-steps__node" data-last={index === steps.length - 1} aria-hidden="true" />
            <span className="done-steps__title">{step.title}</span>
            <span className="mono muted selectable">
              {step.command}
              {index === steps.length - 1 && ` (${initTarget.firstCommit})`}
            </span>
          </li>
        ))}
      </ol>
      <div className="init__actions">
        <button
          className="btn btn--primary btn--lg"
          // Opens the new repo once init really creates one.
          onClick={() => go({ screen: "map" })}
        >
          Open {initTarget.name}
        </button>
        <button className="btn btn--lg" onClick={() => go({ screen: "map" })}>
          Back to burrow map
        </button>
        <DigInButton label="Init another folder" className="btn--lg" />
      </div>
    </InitLayout>
  );
}
