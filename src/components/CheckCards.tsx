import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { useCi } from "../state/ci";
import { useSettings } from "../state/settings";
import { useUpdates } from "../state/updates";
import { SwitchRow } from "./Switch";

export function ChecksCard() {
  const { settings, update } = useSettings();

  const setCiStatus = async (ciStatus: boolean) => {
    await update({ ciStatus });
    if (ciStatus) await useCi.getState().refreshAll();
    else useCi.getState().forget();
  };

  return (
    <section className="card settings__card">
      <h2 className="card__title">GitHub checks</h2>
      <SwitchRow
        title="Show checks and releases"
        note="For repos with a signed-in account. Off means Warren never asks GitHub about them."
        checked={settings.ciStatus}
        onChange={(on) => void setCiStatus(on)}
      />
      <SwitchRow
        title="Notify when checks start failing"
        note="A Windows notification, also while Warren sits in the tray."
        checked={settings.ciStatus && settings.ciNotifications}
        onChange={(ciNotifications) => void update({ ciNotifications })}
      />
    </section>
  );
}

export function UpdatesCard() {
  const { settings, update: save } = useSettings();
  const { update, checking, installing, latest, error, look, install } = useUpdates();
  const [version, setVersion] = useState("");

  useEffect(() => {
    getVersion().then(setVersion, () => setVersion(""));
  }, []);

  return (
    <section className="card settings__card">
      <header className="settings__header">
        <h2 className="card__title">Updates</h2>
        {version && <span className="pill pill--quiet mono">v{version}</span>}
      </header>
      <SwitchRow
        title="Check for new versions"
        note="Looks once when Warren starts. It always asks before installing."
        checked={settings.checkUpdates}
        onChange={(checkUpdates) => void save({ checkUpdates })}
      />
      <div className="settings__links">
        <button className="link-btn" disabled={settings.offline || checking} onClick={() => void look(true)}>
          {checking ? "Checking" : "Check now"}
        </button>
        {update && (
          <button className="link-btn" disabled={settings.offline || installing} onClick={() => void install()}>
            {installing ? "Installing" : `Install ${update.version} and restart`}
          </button>
        )}
      </div>
      {latest && (
        <p className="muted" role="status">
          You have the latest version.
        </p>
      )}
      {error && (
        <div className="notice notice--error" role="alert">
          <span className="selectable">{error}</span>
        </div>
      )}
    </section>
  );
}
