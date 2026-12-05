import { BRANCH_OPTIONS, Segmented } from "../../components/Segmented";
import { initTarget } from "../../mock/data";
import { initSteps, TEMPLATES, useInit } from "../../state/init";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

export function InitDetails() {
  const go = useRouter((s) => s.go);
  const options = useInit();
  const { message, template, branch, readme, update } = options;

  return (
    <InitLayout step={2}>
      <div className="init__columns init__columns--wide">
        <form
          className="init-form"
          onSubmit={(e) => {
            e.preventDefault();
            go({ screen: "initDone" });
          }}
        >
          <h1>Set up {initTarget.name}</h1>
          <label className="field">
            <span className="field__label">First commit message</span>
            <input className="input" value={message} onChange={(e) => update({ message: e.target.value })} />
          </label>
          <div className="field">
            <span className="field__label">.gitignore template</span>
            <div className="field__chips" role="group" aria-label=".gitignore template">
              {TEMPLATES.map((name) => (
                <button
                  type="button"
                  key={name}
                  className="pill"
                  aria-pressed={template === name}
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
                checked={readme}
                onChange={(e) => update({ readme: e.target.checked })}
              />
              Add a README.md
            </label>
            <label className="field__check muted">
              <input type="checkbox" className="check" disabled />
              Publish to GitHub after (coming in v1.1)
            </label>
          </div>
          <div className="init__actions">
            <button type="button" className="btn btn--lg" onClick={() => go({ screen: "initChoose" })}>
              Back
            </button>
            <button className="btn btn--cta btn--lg" disabled={!message.trim()}>
              Dig in
            </button>
          </div>
        </form>
        <section className="card card--raised commands">
          <h2 className="card__title">What Warren will run</h2>
          <ol className="selectable">
            {initSteps(options).map((step, index) => (
              <li key={step.command} className="mono">
                <span className="commands__number">{index + 1}</span>
                {step.command}
              </li>
            ))}
          </ol>
          <p className="commands__note muted">
            Nothing leaves this PC. You can see every command before it runs.
          </p>
        </section>
      </div>
    </InitLayout>
  );
}
