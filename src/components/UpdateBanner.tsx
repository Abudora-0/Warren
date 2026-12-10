import { useSettings } from "../state/settings";
import { useUpdates } from "../state/updates";
import "./Notices.css";

/** Says a newer Warren is ready. Nothing is installed until the person says so. */
export function UpdateBanner() {
  const { update, installing, error, dismissed, install, dismiss } = useUpdates();
  const offline = useSettings((s) => s.settings.offline);
  if (!update || dismissed) return null;

  return (
    <div className={error ? "notice notice--error update" : "notice update"} role="status">
      <span className="selectable">
        {error ??
          (installing
            ? `Getting Warren ${update.version}. It will restart when it is ready.`
            : `Warren ${update.version} is ready. You have ${update.current}.`)}
      </span>
      <button
        className="link-btn"
        disabled={installing || offline}
        title={offline ? "Working offline." : undefined}
        onClick={() => void install()}
      >
        {installing ? "Installing" : "Install and restart"}
      </button>
      <button className="link-btn" disabled={installing} onClick={dismiss}>
        Later
      </button>
    </div>
  );
}
