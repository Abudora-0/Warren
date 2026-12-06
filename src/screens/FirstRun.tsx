import { useEffect, useState } from "react";
import { api, errorMessage, pickFolder, pickGitExecutable } from "../lib/ipc";
import { plural } from "../lib/format";
import type { GitInfo } from "../model";
import { useRepos } from "../state/repos";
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

function GitMissing({ git }: { git: GitInfo }) {
  const checkGit = useRepos((s) => s.checkGit);
  const { settings, update } = useSettings();

  const useGit = async (gitPath: string | null) => {
    await update({ gitPath });
    await checkGit();
  };

  const browse = async () => {
    const gitPath = await pickGitExecutable();
    if (gitPath) await useGit(gitPath);
  };

  return (
    <div className="first-run__copy">
      <span className="pill pill--danger first-run__pill">git is not ready</span>
      <h1>Warren needs git first.</h1>
      <p className="first-run__lead muted selectable">{git.problem}</p>
      {git.path && <p className="mono muted selectable">{git.path}</p>}
      <div className="first-run__actions">
        <button className="btn btn--primary btn--lg" onClick={() => void api.openGitDownload()}>
          Get git for Windows
        </button>
        <button className="btn btn--lg" onClick={() => void browse()}>
          Browse for git.exe
        </button>
        {settings.gitPath && (
          <button className="btn btn--lg" onClick={() => void useGit(null)}>
            Find automatically
          </button>
        )}
        <button className="btn btn--lg" onClick={() => void checkGit()}>
          Check again
        </button>
      </div>
    </div>
  );
}

function ChooseFolders({ version }: { version: string }) {
  const go = useRouter((s) => s.go);
  const { roots, addRoot, scan } = useRepos();
  const [folders, setFolders] = useState<{ path: string; note: string }[]>(() =>
    roots.map((path) => ({ path, note: "Watched" })),
  );
  const [skipped, setSkipped] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [looking, setLooking] = useState(true);
  const chosen = folders.filter(({ path }) => !skipped.includes(path));

  const offer = (paths: string[], note: string) =>
    setFolders((list) => [
      ...list,
      ...paths
        .filter((path) => !list.some((item) => item.path.toLowerCase() === path.toLowerCase()))
        .map((path) => ({ path, note })),
    ]);

  useEffect(() => {
    api
      .suggestRoots()
      .then((paths) => offer(paths, "Suggested"))
      .catch((e) => setError(errorMessage(e)))
      .finally(() => setLooking(false));
  }, []);

  const toggle = (path: string) =>
    setSkipped((list) =>
      list.includes(path) ? list.filter((item) => item !== path) : [...list, path],
    );

  const add = async () => {
    const path = await pickFolder();
    if (path) offer([path], "Added by you");
  };

  const start = async () => {
    try {
      for (const { path } of chosen) await addRoot(path);
      go({ screen: "map" });
      void scan();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <div className="first-run__copy">
      <span className="pill pill--ok first-run__pill">git {version} found on this PC</span>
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
        {folders.length === 0 && (
          <p className="muted" role="status">
            {looking
              ? "Looking for project folders"
              : "No usual project folders found. Add the one you use."}
          </p>
        )}
        {folders.map(({ path, note }) => (
          <label key={path} className="first-run__folder">
            <input
              type="checkbox"
              className="check"
              checked={!skipped.includes(path)}
              onChange={() => toggle(path)}
            />
            <span className="mono">{path}</span>
            <span className="first-run__note muted">{note}</span>
          </label>
        ))}
      </fieldset>
      {error && (
        <p className="notice notice--error" role="alert">
          <span>{error}</span>
        </p>
      )}
      <div className="first-run__actions">
        <button
          className="btn btn--primary btn--lg"
          disabled={chosen.length === 0}
          onClick={() => void start()}
        >
          Scan {plural(chosen.length, "folder")}
        </button>
        <button className="btn btn--lg" onClick={() => void add()}>
          Add another folder
        </button>
      </div>
    </div>
  );
}

export function FirstRun() {
  const git = useRepos((s) => s.git);

  return (
    <div className="first-run">
      {git && (git.problem ? <GitMissing git={git} /> : <ChooseFolders version={git.version ?? ""} />)}
      <Burrow />
    </div>
  );
}
