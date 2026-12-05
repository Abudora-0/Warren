import { useEffect, useState, type FormEvent } from "react";
import { plural } from "../lib/format";
import { api } from "../lib/ipc";
import type { Changes, Identity } from "../model";
import { useDetail, useDraft } from "../state/detail";
import { IdentityForm } from "./IdentityForm";
import "./CommitBox.css";

function RepoIdentity() {
  const { repoId, busy, saveIdentity, dismiss } = useDetail();
  const [known, setKnown] = useState<Identity | null>(null);

  useEffect(() => {
    if (repoId) void api.getIdentity(repoId).then(setKnown);
  }, [repoId]);

  return (
    <IdentityForm
      known={known}
      busy={busy}
      onSave={({ name, email, global }) => void saveIdentity(name, email, global)}
      onCancel={dismiss}
    />
  );
}

export function CommitBox({ changes }: { changes: Changes }) {
  const { busy, needsIdentity, setDraft, commit } = useDetail();
  const draft = useDraft();
  const [detailed, setDetailed] = useState(draft.body !== "");

  const staged = changes.files.filter((file) => file.staged).length;
  const conflicted = changes.files.some((file) => file.unstaged === "U");
  const blocked = changes.inProgress !== null || conflicted;
  const label = staged
    ? `Commit ${plural(staged, "file")}`
    : `Commit all ${plural(changes.files.length, "file")}`;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!blocked && draft.subject.trim()) void commit();
  };

  if (needsIdentity) return <RepoIdentity />;

  return (
    <form
      className="commit-box"
      onSubmit={submit}
      onKeyDown={(event) => {
        if (event.key !== "Enter" || !event.ctrlKey) return;
        event.preventDefault();
        event.currentTarget.requestSubmit();
      }}
    >
      <input
        className="input"
        aria-label="Commit message"
        placeholder="Describe this change"
        value={draft.subject}
        onChange={(e) => setDraft({ ...draft, subject: e.target.value })}
      />
      {detailed ? (
        <textarea
          className="input"
          aria-label="Commit details"
          placeholder="More detail, if it helps"
          rows={3}
          value={draft.body}
          onChange={(e) => setDraft({ ...draft, body: e.target.value })}
        />
      ) : (
        <button type="button" className="link-btn commit-box__more" onClick={() => setDetailed(true)}>
          Add details
        </button>
      )}
      <button
        type="submit"
        className="btn btn--primary"
        disabled={busy || blocked || !draft.subject.trim()}
      >
        {busy ? "Working" : label}
      </button>
      {conflicted ? (
        <p className="muted commit-box__hint">Resolve the conflicted files before committing.</p>
      ) : (
        !staged && <p className="muted commit-box__hint">Nothing is ticked, so everything goes in.</p>
      )}
    </form>
  );
}
