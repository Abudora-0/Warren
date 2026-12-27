import type { ReactNode } from "react";
import { Logo } from "../components/Logo";
import { digIn } from "../state/init";
import { useRouter, type Route } from "../state/router";
import "./NavRail.css";

type Section = "repos" | "new" | "guide" | "settings";

const SECTION: Partial<Record<Route["screen"], Section>> = {
  map: "repos",
  repo: "repos",
  commit: "repos",
  changes: "repos",
  publish: "repos",
  initChoose: "new",
  initDetails: "new",
  initDone: "new",
  guide: "guide",
  settings: "settings",
};

/** Repos is home, so it wears the Warren logo. The others are line drawings. */
const ICONS: Record<Exclude<Section, "repos">, ReactNode> = {
  new: (
    <>
      <path d="M4 20V11a8 8 0 0 1 16 0v9" />
      <path d="M12 10v8M8 14h8" />
    </>
  ),
  guide: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.6v.3" />
      <path d="M12 17v.1" />
    </>
  ),
  settings: (
    <>
      <path d="M4 8h9M19 8h1M4 16h1M11 16h9" />
      <circle cx="16" cy="8" r="2.5" />
      <circle cx="8" cy="16" r="2.5" />
    </>
  ),
};

/** The one place to move around from, on the left of every screen. */
export function NavRail() {
  const { route, go } = useRouter();
  const current = SECTION[route.screen];

  const items: { section: Section; label: string; hint: string; open: () => void }[] = [
    { section: "repos", label: "Repos", hint: "All your repos (Ctrl+1)", open: () => go({ screen: "map" }) },
    { section: "new", label: "New repo", hint: "Turn a folder into a repo (Ctrl+N)", open: digIn },
    { section: "guide", label: "Guide", hint: "How to use Warren (F1)", open: () => go({ screen: "guide" }) },
    { section: "settings", label: "Settings", hint: "Settings (Ctrl+,)", open: () => go({ screen: "settings" }) },
  ];

  return (
    <nav className="rail" aria-label="Main">
      {items.map(({ section, label, hint, open }) => (
        <button
          key={section}
          className="rail__item"
          title={hint}
          aria-current={section === current ? "page" : undefined}
          onClick={open}
        >
          {section === "repos" ? (
            <Logo size={36} />
          ) : (
            <svg className="rail__icon" width="24" height="24" viewBox="0 0 24 24" aria-hidden="true">
              {ICONS[section]}
            </svg>
          )}
          {label}
        </button>
      ))}
    </nav>
  );
}
