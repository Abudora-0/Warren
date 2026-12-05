import { useInit } from "../state/init";
import { useRepos } from "../state/repos";
import { useRouter, type Route } from "../state/router";
import { useSettings } from "../state/settings";
import "./Sidebar.css";

export function DigInButton({ label = "Dig in: new repo from folder", className = "btn--block" }) {
  const go = useRouter((s) => s.go);
  const reset = useInit((s) => s.reset);
  const branch = useSettings((s) => s.settings.defaultBranch);

  return (
    <button
      className={`btn btn--cta ${className}`}
      onClick={() => {
        reset(branch);
        go({ screen: "initChoose" });
      }}
    >
      {label}
    </button>
  );
}

export function Sidebar({ showFolders = false }: { showFolders?: boolean }) {
  const { route, lastRepoId, go } = useRouter();
  const roots = useRepos((s) => s.roots);
  const firstRepoId = useRepos((s) => s.repos[0]?.id ?? "");

  const links: { label: string; to: Route }[] = [
    { label: "Burrow map", to: { screen: "map" } },
    { label: "Repo detail", to: { screen: "repo", repoId: lastRepoId || firstRepoId } },
    { label: "Settings", to: { screen: "settings" } },
  ];

  return (
    <aside className="sidebar">
      <nav className="sidebar__nav" aria-label="Main">
        {links.map(({ label, to }) => (
          <button
            key={label}
            className="sidebar__link"
            aria-current={route.screen === to.screen ? "page" : undefined}
            onClick={() => go(to)}
          >
            {label}
          </button>
        ))}
      </nav>
      {showFolders && (
        <>
          <h2 className="section-label sidebar__label">Watching</h2>
          <ul className="sidebar__roots">
            {roots.map((root) => (
              <li key={root} className="mono" title={root}>
                {root}
              </li>
            ))}
          </ul>
          <DigInButton />
        </>
      )}
    </aside>
  );
}
