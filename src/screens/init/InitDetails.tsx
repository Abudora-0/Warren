import { useEffect } from "react";
import { BRANCH_OPTIONS, Segmented } from "../../components/Segmented";
import { fileSize, plural } from "../../lib/format";
import type { InitCheck, InitPlan } from "../../model";
import { TEMPLATES, useInit } from "../../state/init";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

/** Waits for typing to pause before asking git again. */
const PLAN_DELAY = 250;

const IGNORE_OPTIONS = [
  { value: "keep", label: "Keep mine as it is" },
  { value: "append", label: "Add rules to it" },
] as const;

function warnings(check: InitCheck, plan: InitPlan): string[] {
  return [
    ...(plan.files === 0 ? ["There is nothing to commit yet. Add a README or some files."] : []),
    ...(check.parentRepo ? [`This folder sits inside the repo at ${check.parentRepo}.`] : []),
    ...plan.large.map((file) => `${file.path} is ${fileSize(file.bytes)} and would be committed.`),
    ...plan.nested.map(
      (path) => `${path} is a repo of its own. Git will note where it is, not save its files.`,
    ),
  ];
}

function Commands() {
  const { plan, error } = useInit();

  return (
    <section className="card card--raised commands">
      <h2 className="card__title">What Warren will run</h2>
      {plan ? (
        <>
          <ol className="selectable">
            {plan.steps.map((step, index) => (
              <li key={step.command} className="mono">
                <span className="commands__number">{index + 1}</span>
                {step.command}
              </li>
            ))}
          </ol>
          <p className="commands__note">
            First commit: {plural(plan.files, "file")}, {fileSize(plan.bytes)}.
          </p>
        </>
      ) : (
        !error && (
          <p className="muted" role="status">
            Working out the steps
          </p>
        )
      )}
      {error && (
        <p className="init__problem selectable" role="alert">
          {error}
        </p>
      )}
      <p className="commands__note muted">
        Nothing leaves this PC. You can see every command before it runs.
      </p>
    </section>
  );
}

export function InitDetails() {
  const go = useRouter((s) => s.go);
  const { check, options, plan, busy, publishAfter, update, loadPlan, run, setPublishAfter } =
    useInit();
  const { message, template, branch, readme, appendGitignore } = options;
  const keepsIgnore = Boolean(check?.hasGitignore) && !appendGitignore;

  useEffect(() => {
    const timer = setTimeout(() => void loadPlan(), PLAN_DELAY);
    return () => clearTimeout(timer);
  }, [options, loadPlan]);

  if (!check) {
    return (
      <InitLayout step={1}>
        <button className="btn btn--cta btn--lg" onClick={() => go({ screen: "initChoose" })}>
          Choose a folder first
        </button>
      </InitLayout>
    );
  }

  return (
    <InitLayout step={2}>
      <div className="init__columns init__columns--wide">
        <form
          className="init-form"
          onSubmit={(e) => {
            e.preventDefault();
            void run();
          }}
        >
          <h1>Set up {check.name}</h1>
          <label className="field">
            <span className="field__label">First commit message</span>
            <input className="input" value={message} onChange={(e) => update({ message: e.target.value })} />
          </label>
          <div className="field">
            <span className="field__label">.gitignore template</span>
            {check.hasGitignore && (
              <Segmented
                label="Existing .gitignore"
                options={IGNORE_OPTIONS}
                value={appendGitignore ? "append" : "keep"}
                onChange={(value) => update({ appendGitignore: value === "append" })}
              />
            )}
            <div className="field__chips" role="group" aria-label=".gitignore template">
              {TEMPLATES.map((name) => (
                <button
                  type="button"
                  key={name}
                  className="pill"
                  aria-pressed={!keepsIgnore && template === name}
                  disabled={keepsIgnore}
                  onClick={() => update({ template: name })}
                >
                  {name}
                </button>
              ))}
            </div>
          </div>
          <div className="field">
            <span className="field__label">Default branch</span>
            <Segmented
              mono
              label="Default branch"
              options={BRANCH_OPTIONS}
              value={branch}
              onChange={(value) => update({ branch: value })}
            />
          </div>
          <div className="field">
            <label className="field__check">
              <input
                type="checkbox"
                className="check"
                checked={readme && !check.hasReadme}
                disabled={check.hasReadme}
                onChange={(e) => update({ readme: e.target.checked })}
              />
              {check.hasReadme ? "Your README stays as it is" : "Add a README.md"}
            </label>
            <label className="field__check">
              <input
                type="checkbox"
                className="check"
                checked={publishAfter}
                onChange={(e) => setPublishAfter(e.target.checked)}
              />
              Publish to GitHub after
            </label>
          </div>
          {plan &&
            warnings(check, plan).map((warning) => (
              <p key={warning} className="notice selectable" role="status">
                {warning}
              </p>
            ))}
          <div className="init__actions">
            <button type="button" className="btn btn--lg" onClick={() => go({ screen: "initChoose" })}>
              Back
            </button>
            <button
              className="btn btn--cta btn--lg"
              disabled={busy || !message.trim() || !plan || plan.files === 0}
            >
              {busy ? "Digging" : "Dig in"}
            </button>
          </div>
        </form>
        <Commands />
      </div>
    </InitLayout>
  );
}
