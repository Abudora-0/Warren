import { useState } from "react";
import { plural } from "../lib/format";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import "./FirstRun.css";

function Burrow() {
  return (
    <svg className="first-run__art" viewBox="0 0 480 560" aria-hidden="true">
      <rect x="1" y="1" width="478" height="558" rx="24" fill="var(--ink)" />
      <path
        d="M140 330L330 190L360 420L140 330L360 420M110 120L140 330L230 500"
        fill="none"
        stroke="var(--lilac)"
        strokeWidth="10"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle cx="140" cy="330" r="80" fill="var(--pistachio)" />
      <circle cx="330" cy="190" r="55" fill="var(--rose)" />
      <circle cx="360" cy="420" r="40" fill="var(--cream)" />
      <circle cx="110" cy="120" r="28" fill="var(--orchid)" />
      <circle cx="230" cy="500" r="30" fill="var(--pistachio)" />
    </svg>
  );
}

export function FirstRun() {
  const go = useRouter((s) => s.go);
  const roots = useSettings((s) => s.roots);
  const [skipped, setSkipped] = useState<string[]>([]);
  const chosen = roots.length - skipped.filter((path) => roots.includes(path)).length;

  const toggle = (path: string) =>
    setSkipped((list) =>
      list.includes(path) ? list.filter((item) => item !== path) : [...list, path],
    );

  return (
    <div className="first-run">
      <div className="first-run__copy">
        <span className="pill pill--ok first-run__pill">git found on this PC</span>
        <h1>Let's find your repos.</h1>
        <p className="first-run__lead muted">
          Warren looks inside the folders you choose, finds every git repo, and keeps them in one
          place. Everything stays on this PC.
        </p>
        <fieldset className="card card--raised first-run__folders">
          <legend className="visually-hidden">Folders to scan</legend>
          <div className="first-run__question" aria-hidden="true">
            Where do you keep your projects?
          </div>
          {roots.map((path) => (
            <label key={path} className="first-run__folder">
              <input
                type="checkbox"
                className="check"
                checked={!skipped.includes(path)}
                onChange={() => toggle(path)}
              />
              <span className="mono">{path}</span>
              <span className="first-run__note muted">Suggested</span>
            </label>
          ))}
        </fieldset>
        <div className="first-run__actions">
          <button
            className="btn btn--primary btn--lg"
            disabled={chosen === 0}
            onClick={() => go({ screen: "map" })}
          >
            Scan {plural(chosen, "folder")}
          </button>
          <button className="btn btn--lg" onClick={() => go({ screen: "settings" })}>
            Add another folder
          </button>
        </div>
      </div>
      <Burrow />
    </div>
  );
}
