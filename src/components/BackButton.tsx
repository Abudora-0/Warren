import { useInit } from "../state/init";
import { useRepos } from "../state/repos";
import { parentOf, useRouter } from "../state/router";
import "./BackButton.css";

/** Sits above the title of every screen that has somewhere to go back to. */
export function BackButton() {
  const { route, from, go } = useRouter();
  const repos = useRepos((s) => s.repos);
  // Leaving while a folder is being changed would hide how it went.
  const busy = useInit((s) => s.busy);
  const to = parentOf(route, from);
  if (!to) return null;

  let label = "Back";
  if (to.screen === "map") label = "All repos";
  else if (to.screen === "repo") {
    const name = repos.find((repo) => repo.id === to.repoId)?.name;
    if (name) label = `Back to ${name}`;
  }

  return (
    <button className="back" disabled={busy} onClick={() => go(to)}>
      <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
        <path d="M8.5 2.5 4 7l4.5 4.5" />
      </svg>
      {label}
    </button>
  );
}
