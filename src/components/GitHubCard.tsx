import { useEffect, useState } from "react";
import { useAccounts } from "../state/accounts";
import { useSettings } from "../state/settings";
import "./GitHubCard.css";

function WaitingForApproval() {
  const { signIn, cancel, openPage } = useAccounts();
  const [copied, setCopied] = useState(false);
  if (!signIn) return null;

  const copy = async () => {
    await navigator.clipboard.writeText(signIn.userCode);
    setCopied(true);
  };

  return (
    <div className="github__waiting">
      <span className="field__label">Your code</span>
      <span className="github__code mono selectable">{signIn.userCode}</span>
      <p className="muted" role="status">
        GitHub opened in your browser. Enter the code there and approve Warren. This code works until{" "}
        {new Date(signIn.expiresAt * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}.
      </p>
      <div className="settings__links">
        <button className="link-btn" onClick={() => void copy()}>
          {copied ? "Copied" : "Copy code"}
        </button>
        <button className="link-btn" onClick={() => void openPage()}>
          Open GitHub again
        </button>
        <button className="link-btn link-btn--danger" onClick={() => void cancel()}>
          Cancel
        </button>
      </div>
    </div>
  );
}

export function GitHubCard() {
  const { accounts, signIn, starting, error, start, cancel, signOut } = useAccounts();
  const offline = useSettings((s) => s.settings.offline);

  // Going offline ends a sign-in that is still waiting.
  useEffect(() => {
    if (offline && signIn) void cancel();
  }, [offline, signIn, cancel]);

  return (
    <section className="card settings__card">
      <header className="settings__header">
        <h2 className="card__title">GitHub accounts</h2>
        {!signIn && (
          <button className="btn btn--cta" disabled={offline || starting} onClick={() => void start()}>
            {accounts.length > 0 ? "Sign in with another account" : "Sign in with GitHub"}
          </button>
        )}
      </header>

      {offline && <p className="muted">Working offline. Turn that off to sign in.</p>}
      {error && (
        <div className="notice notice--error" role="alert">
          <span className="selectable">{error}</span>
        </div>
      )}
      <WaitingForApproval />

      {accounts.length === 0 ? (
        !signIn &&
        !offline && (
          <p className="muted">Sign in to publish folders and see how your checks are doing. Warren asks GitHub for nothing until you do.</p>
        )
      ) : (
        <ul className="github__accounts">
          {accounts.map((account) => (
            <li key={account.id}>
              <span className="github__login">{account.login}</span>
              {account.name && <span className="muted">{account.name}</span>}
              {account.host !== "github.com" && <span className="pill pill--quiet mono">{account.host}</span>}
              <button
                className="link-btn link-btn--danger github__out"
                aria-label={`Sign out ${account.login}`}
                onClick={() => void signOut(account.id)}
              >
                Sign out
              </button>
            </li>
          ))}
        </ul>
      )}
      {accounts.length > 0 && (
        <p className="muted github__note">
          Signing out forgets the sign-in on this PC. To cancel it on GitHub too, remove Warren under Settings, then Applications, on github.com.
        </p>
      )}
    </section>
  );
}
