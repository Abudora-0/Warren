import { useEffect, useState, type FormEvent } from "react";
import { api } from "../lib/ipc";
import { useDetail } from "../state/detail";

/** Shown when git has no name or email to put on a commit. */
export function IdentityForm() {
  const { repoId, busy, saveIdentity, dismiss } = useDetail();
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [global, setGlobal] = useState(false);

  // One of the two may already be set.
  useEffect(() => {
    if (!repoId) return;
    void api.getIdentity(repoId).then((identity) => {
      setName((current) => current || (identity.name ?? ""));
      setEmail((current) => current || (identity.email ?? ""));
    });
  }, [repoId]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void saveIdentity(name, email, global);
  };

  return (
    <form className="commit-box" onSubmit={submit}>
      <p className="commit-box__hint">
        Git needs a name and email to put on your commits. They are saved in git's own settings.
      </p>
      <input
        className="input"
        aria-label="Your name"
        placeholder="Your name"
        value={name}
        onChange={(e) => setName(e.target.value)}
      />
      <input
        className="input"
        type="email"
        aria-label="Your email"
        placeholder="you@example.com"
        value={email}
        onChange={(e) => setEmail(e.target.value)}
      />
      <label className="commit-box__scope">
        <input
          type="checkbox"
          className="check"
          checked={global}
          onChange={(e) => setGlobal(e.target.checked)}
        />
        Use for every repo on this PC
      </label>
      <div className="commit-box__actions">
        <button type="button" className="btn" onClick={dismiss}>
          Cancel
        </button>
        <button
          type="submit"
          className="btn btn--primary"
          disabled={busy || !name.trim() || !email.trim()}
        >
          Save and commit
        </button>
      </div>
    </form>
  );
}
