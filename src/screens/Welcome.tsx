import { useState } from "react";
import { useAccounts } from "../state/accounts";
import { useRouter } from "../state/router";

const KEY = "warren.welcomed";

/** Points a new person at the guide until they open it, close it or sign in. */
export function Welcome() {
  const go = useRouter((s) => s.go);
  const signedIn = useAccounts((s) => s.accounts.length > 0);
  const [seen, setSeen] = useState(() => localStorage.getItem(KEY) !== null);
  if (seen || signedIn) return null;

  const done = () => {
    localStorage.setItem(KEY, "yes");
    setSeen(true);
  };

  return (
    <div className="notice welcome" role="note">
      <span>New to Warren? The guide takes you from here to your first push.</span>
      <button
        className="btn btn--primary"
        onClick={() => {
          done();
          go({ screen: "guide" });
        }}
      >
        Open the guide
      </button>
      <button className="link-btn" onClick={done}>
        Not now
      </button>
    </div>
  );
}
