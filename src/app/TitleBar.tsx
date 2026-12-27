import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Logo } from "../components/Logo";
import "./TitleBar.css";

function WindowControls() {
  if (!isTauri()) return null;
  const appWindow = getCurrentWindow();

  return (
    <div className="window-controls">
      <button aria-label="Minimise" onClick={() => appWindow.minimize()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2 6h8" />
        </svg>
      </button>
      <button aria-label="Maximise or restore" onClick={() => appWindow.toggleMaximize()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <rect x="2" y="2" width="8" height="8" rx="1.5" />
        </svg>
      </button>
      <button className="window-controls__close" aria-label="Close" onClick={() => appWindow.close()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
        </svg>
      </button>
    </div>
  );
}

export function TitleBar() {
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar__brand">
        <Logo size={26} />
        <span className="titlebar__wordmark">warren</span>
      </div>
      <WindowControls />
    </header>
  );
}
