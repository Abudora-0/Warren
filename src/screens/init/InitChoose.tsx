import { folderChecks, initTarget } from "../../mock/data";
import { useRouter } from "../../state/router";
import { InitLayout } from "./InitLayout";

export function InitChoose() {
  const go = useRouter((s) => s.go);

  return (
    <InitLayout step={1}>
      <header className="init__intro">
        <h1>Which folder becomes a repo?</h1>
        <p className="muted">Drop a folder on the arch, or browse. Warren checks it before touching anything.</p>
      </header>
      <div className="init__columns">
        <div className="arch">
          <svg width="120" height="120" viewBox="0 0 120 120" aria-hidden="true">
            <path
              d="M20 108V62a40 40 0 0 1 80 0v46"
              fill="var(--orchid)"
              stroke="var(--ink)"
              strokeWidth="5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
            <circle cx="60" cy="80" r="10" fill="var(--pistachio)" stroke="var(--ink)" strokeWidth="3" />
          </svg>
          <strong>Drop a folder here</strong>
          <button className="btn btn--cta" onClick={() => go({ screen: "initDetails" })}>
            Browse folders
          </button>
        </div>
        <section className="card card--raised folder-check">
          <h2 className="card__title">Folder check</h2>
          <div className="folder-check__path mono selectable">{initTarget.path}</div>
          <ul>
            {folderChecks.map((check) => (
              <li key={check.title}>
                <span
                  className="folder-check__dot"
                  data-warn={check.warn}
                  role="img"
                  aria-label={check.warn ? "Warning" : "Passed"}
                />
                <div>
                  <div className="folder-check__title">{check.title}</div>
                  <div className="folder-check__note muted">{check.note}</div>
                </div>
              </li>
            ))}
          </ul>
        </section>
      </div>
      <p className="init__footnote muted">
        A folder that is already a repo opens in Warren instead of being re-initialised.
      </p>
    </InitLayout>
  );
}
