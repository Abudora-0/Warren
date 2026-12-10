import { SHORTCUTS } from "../app/shortcuts";
import { Sidebar } from "../app/Sidebar";
import { ChecksCard, UpdatesCard } from "../components/CheckCards";
import { GitHubCard } from "../components/GitHubCard";
import { Notices } from "../components/Notices";
import { BRANCH_OPTIONS, Segmented } from "../components/Segmented";
import { SwitchRow } from "../components/Switch";
import { plural } from "../lib/format";
import { pickGitExecutable } from "../lib/ipc";
import { isWithin } from "../lib/paths";
import { useRepos } from "../state/repos";
import { useSettings } from "../state/settings";
import "./Settings.css";

function WatchedFolders() {
  const { repos, roots, pickAndWatch, removeRoot } = useRepos();

  return (
    <section className="card settings__card">
      <header className="settings__header">
        <h2 className="card__title">Watched folders</h2>
        <button className="btn btn--cta" onClick={() => void pickAndWatch()}>
          Add folder
        </button>
      </header>
      {roots.length === 0 ? (
        <p className="muted">No folders yet. Add one and Warren will dig through it.</p>
      ) : (
        <ul className="settings__roots">
          {roots.map((root) => (
            <li key={root}>
              <span className="mono selectable">{root}</span>
              <span className="settings__count muted">
                {plural(repos.filter((repo) => isWithin(repo.path, root)).length, "repo")}
              </span>
              <button
                className="link-btn link-btn--danger"
                aria-label={`Stop watching ${root}`}
                title="Stops watching. Your files are not touched."
                onClick={() => void removeRoot(root)}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function GitCard() {
  const { git, checkGit, scan } = useRepos();
  const { settings, update } = useSettings();

  const useGit = async (gitPath: string | null) => {
    await update({ gitPath });
    await checkGit();
    void scan();
  };

  const browse = async () => {
    const path = await pickGitExecutable();
    if (path) await useGit(path);
  };

  return (
    <section className="card settings__card">
      <h2 className="card__title">Git</h2>
      <div className="field">
        <span className="field__label">Git executable</span>
        <div className="settings__git">
          <span className="settings__path mono selectable">
            {git ? (git.path ?? "not found") : "Looking for git"}
          </span>
          {!git ? (
            <span className="pill pill--quiet">checking</span>
          ) : git.problem ? (
            <span className="pill pill--danger">not usable</span>
          ) : (
            <span className="pill pill--ok">v{git.version}</span>
          )}
        </div>
        {git?.problem && <p className="settings__problem">{git.problem}</p>}
        <div className="settings__links">
          <button className="link-btn" onClick={() => void browse()}>
            Browse for git.exe
          </button>
          {settings.gitPath && (
            <button className="link-btn" onClick={() => void useGit(null)}>
              Find automatically
            </button>
          )}
        </div>
      </div>
      <div className="field">
        <span className="field__label">Default branch name</span>
        <Segmented
          mono
          label="Default branch name"
          options={BRANCH_OPTIONS}
          value={settings.defaultBranch}
          onChange={(defaultBranch) => void update({ defaultBranch })}
        />
      </div>
      <label className="field">
        <span className="field__label">AI trailer patterns to flag, one per line. * matches anything.</span>
        <textarea
          className="input mono"
          rows={6}
          spellCheck={false}
          value={settings.trailerPatterns.join("\n")}
          onChange={(e) => void update({ trailerPatterns: e.target.value.split("\n") })}
        />
      </label>
    </section>
  );
}

function ShortcutsCard() {
  return (
    <section className="card settings__card">
      <h2 className="card__title">Keyboard</h2>
      <dl className="settings__keys">
        {SHORTCUTS.map(({ keys, does }) => (
          <div key={keys}>
            <dt className="mono">{keys}</dt>
            <dd>{does}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function Settings() {
  const { settings, error, update } = useSettings();

  return (
    <>
      <Sidebar />
      <div className="settings">
        <h1 className="page-title">Settings</h1>
        <Notices />
        {error && (
          <div className="notice notice--error" role="alert">
            <span className="selectable">{error}</span>
          </div>
        )}
        <WatchedFolders />

        <div className="settings__columns">
          <section className="card settings__card">
            <h2 className="card__title">Live updates</h2>
            <SwitchRow
              title="Watch files in real time"
              note="Changes made anywhere show up within seconds."
              checked={settings.liveWatch}
              onChange={(liveWatch) => void update({ liveWatch })}
            />
            <SwitchRow
              title="Start with Windows"
              note="Opens quietly in the tray. Closing the window keeps it there."
              checked={settings.startWithWindows}
              onChange={(startWithWindows) => void update({ startWithWindows })}
            />
            <SwitchRow
              title="Warn before rewriting history"
              note="Always on for pushed commits."
              checked={settings.warnBeforeRewrite}
              onChange={(warnBeforeRewrite) => void update({ warnBeforeRewrite })}
            />
            <SwitchRow
              title="Work offline"
              note="Stops every request to GitHub, and every fetch, pull and push."
              checked={settings.offline}
              onChange={(offline) => void update({ offline })}
            />
          </section>
          <GitCard />
        </div>

        <GitHubCard />

        <div className="settings__columns">
          <ChecksCard />
          <UpdatesCard />
        </div>

        <ShortcutsCard />

        <footer className="settings__footer muted">
          <span>
            Warren is local-first. It reaches the network only to look for a new version at start, and
            when you sign in, sync, publish or open a repo with an account. Work offline stops all of it.
          </span>
        </footer>
      </div>
    </>
  );
}
