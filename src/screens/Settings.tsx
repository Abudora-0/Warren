import { Sidebar } from "../app/Sidebar";
import { BRANCH_OPTIONS, Segmented } from "../components/Segmented";
import { SwitchRow } from "../components/Switch";
import { plural } from "../lib/format";
import { repos } from "../mock/data";
import { useSettings } from "../state/settings";
import "./Settings.css";

const repoCount = (root: string) => repos.filter((repo) => repo.path.startsWith(`${root}\\`)).length;

export function Settings() {
  const { roots, settings, removeRoot, update } = useSettings();

  return (
    <>
      <Sidebar />
      <div className="settings">
        <h1 className="page-title">Settings</h1>

        <section className="card settings__card">
          <header className="settings__header">
            <h2 className="card__title">Watched folders</h2>
            {/* The folder picker arrives with scanning. */}
            <button className="btn btn--cta">Add folder</button>
          </header>
          {roots.length === 0 ? (
            <p className="muted">No folders yet. Add one and Warren will dig through it.</p>
          ) : (
            <ul className="settings__roots">
              {roots.map((root) => (
                <li key={root}>
                  <span className="mono selectable">{root}</span>
                  <span className="settings__count muted">{plural(repoCount(root), "repo")}</span>
                  <button
                    className="link-btn link-btn--danger"
                    aria-label={`Remove ${root}`}
                    onClick={() => removeRoot(root)}
                  >
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <div className="settings__columns">
          <section className="card settings__card">
            <h2 className="card__title">Live updates</h2>
            <SwitchRow
              title="Watch files in real time"
              note="Updates within about 2 seconds."
              checked={settings.liveWatch}
              onChange={(liveWatch) => update({ liveWatch })}
            />
            <SwitchRow
              title="Start with Windows"
              note="Opens quietly in the tray."
              checked={settings.startWithWindows}
              onChange={(startWithWindows) => update({ startWithWindows })}
            />
            <SwitchRow
              title="Warn before rewriting history"
              note="Always on for pushed commits."
              checked={settings.warnBeforeRewrite}
              onChange={(warnBeforeRewrite) => update({ warnBeforeRewrite })}
            />
          </section>

          <section className="card settings__card">
            <h2 className="card__title">Git</h2>
            <div className="field">
              <span className="field__label">Git executable</span>
              <div className="settings__git">
                <span className="settings__path mono selectable">{settings.gitPath}</span>
                <span className="pill pill--ok">v{settings.gitVersion}</span>
              </div>
            </div>
            <div className="field">
              <span className="field__label">Default branch name</span>
              <Segmented
                mono
                label="Default branch name"
                options={BRANCH_OPTIONS}
                value={settings.defaultBranch}
                onChange={(defaultBranch) => update({ defaultBranch })}
              />
            </div>
            <label className="field">
              <span className="field__label">AI trailer patterns to flag, one per line</span>
              <textarea
                className="input mono"
                rows={2}
                spellCheck={false}
                value={settings.trailerPatterns.join("\n")}
                onChange={(e) => update({ trailerPatterns: e.target.value.split("\n") })}
              />
            </label>
          </section>
        </div>

        <footer className="settings__footer muted">
          <span className="pill pill--quiet">GitHub accounts: coming in v1.1</span>
          <span>Warren is local-first and sends nothing anywhere.</span>
        </footer>
      </div>
    </>
  );
}
