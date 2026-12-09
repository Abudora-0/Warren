import { useEffect, useRef, useState } from "react";
import { plural } from "../lib/format";
import { api, errorMessage } from "../lib/ipc";
import type { MessageCheck, Repo, RewritePlan } from "../model";
import { useDetail } from "../state/detail";
import { useRouter } from "../state/router";
import { useSettings } from "../state/settings";
import { MessageEditor } from "./MessageEditor";
import "./EditMessage.css";

const UNCONFIRMED = { pushed: false, main: false, committer: false };

function consequences(plan: RewritePlan): string {
  const safety = "Warren saves a backup ref first and you can undo it.";
  if (plan.pushed) {
    return `This commit is already pushed. After rewording it your branch and the remote disagree until you force push, and anyone who pulled it has to catch up. Warren pushes only when you ask, and only with a lease that fails if the remote has moved.${safety}`;
  }
  if (plan.latest) return `This commit is not pushed yet, so rewording is safe. ${safety}`;
  return `${plural(plan.commits, "commit")} will get new hashes, this one included. None of them are pushed. ${safety}`;
}

function Confirm({
  checked,
  onChange,
  children,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  children: string;
}) {
  return (
    <label className="edit__confirm">
      <input
        type="checkbox"
        className="check"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span>{children}</span>
    </label>
  );
}

interface Props {
  repo: Repo;
  sha: string;
  onClose: () => void;
}

export function EditMessage({ repo, sha, onClose }: Props) {
  const go = useRouter((s) => s.go);
  const rewrite = useDetail((s) => s.rewrite);
  const busy = useDetail((s) => s.busy);
  const { trailerPatterns, warnBeforeRewrite } = useSettings((s) => s.settings);
  const [plan, setPlan] = useState<RewritePlan | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [check, setCheck] = useState<{ of: string; result: MessageCheck } | null>(null);
  const [confirmations, setConfirmations] = useState({ ...UNCONFIRMED, of: "" });
  const [askedAbout, setAskedAbout] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  // A moved branch or new changes can change the answer.
  useEffect(() => {
    if (saving) return;
    let current = true;
    api.previewRewrite(repo.id, sha).then(
      (result) => {
        if (!current) return;
        setPlan(result);
        setMessage((typed) => typed ?? result.message);
      },
      (reason) => current && setError(errorMessage(reason)),
    );
    return () => {
      current = false;
    };
  }, [repo.id, sha, repo.headSha, repo.ahead, repo.dirty.files, repo.dirty.staged]);

  useEffect(() => {
    if (message === null) return;
    let current = true;
    api.checkMessage(message).then(
      (result) => current && setCheck({ of: message, result }),
      (reason) => current && setError(errorMessage(reason)),
    );
    return () => {
      current = false;
    };
  }, [message, trailerPatterns]);

  // Escape backs out one step, but never throws away what was typed.
  const escape = useRef(() => {});
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      escape.current();
    };
    // Capturing, so it is used up before the app takes it to mean "go back".
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  if (!plan || message === null) {
    escape.current = onClose;
    return (
      <section className="card card--raised edit">
        <p className={error ? "edit__error" : "muted"} role="status">
          {error || "Checking what rewording would involve"}
        </p>
      </section>
    );
  }

  // Confirmations hold only for the history they were given about.
  const history = `${plan.head} ${plan.pushed}`;
  const confirmed = confirmations.of === history ? confirmations : UNCONFIRMED;
  const asking = askedAbout === history;
  const confirm = (change: Partial<typeof UNCONFIRMED>) =>
    setConfirmations({ ...confirmed, ...change, of: history });
  const flagged = check?.result.flagged ?? [];
  const ready =
    !plan.blocked &&
    !busy &&
    message.trim() !== "" &&
    message.trim() !== plan.message.trim() &&
    (!plan.pushed || (confirmed.pushed && (!plan.mainBranch || confirmed.main))) &&
    (plan.committers.length === 0 || confirmed.committer);

  escape.current = () => {
    if (saving) return;
    if (asking) setAskedAbout("");
    else if (message === plan.message) onClose();
  };

  const edit = (value: string) => {
    setMessage(value);
    setAskedAbout("");
    setError("");
  };

  const save = async () => {
    // Pushed history already has its checkboxes.
    if (warnBeforeRewrite && !plan.pushed && !asking) {
      setAskedAbout(history);
      return;
    }
    setSaving(true);
    setError("");
    try {
      const done = await rewrite({
        sha,
        head: plan.head,
        message,
        confirmPushed: confirmed.pushed,
        confirmMain: confirmed.main,
        acceptCommitter: confirmed.committer,
      });
      if (done) go({ screen: "commit", repoId: repo.id, sha: done.sha });
    } catch (reason) {
      setError(errorMessage(reason));
    }
    setSaving(false);
    setAskedAbout("");
  };

  return (
    <section
      className="card card--raised edit"
      aria-label="Edit message"
      onKeyDown={(event) => {
        if (event.key !== "Enter" || !event.ctrlKey) return;
        event.preventDefault();
        if (ready) void save();
      }}
    >
      <header className="edit__header">
        <h2 className="card__title">Edit message</h2>
        {flagged.length > 0 && (
          <span className="pill pill--danger" role="status">
            {plural(flagged.length, "AI trailer line")} found
          </span>
        )}
      </header>

      <MessageEditor value={message} flagged={flagged} disabled={saving} onChange={edit} />

      {plan.blocked && !saving ? (
        <p className="edit__warning" role="status">
          {plan.blocked}
        </p>
      ) : (
        <>
          <p className={plan.pushed ? "edit__warning" : "edit__note muted"}>{consequences(plan)}</p>
          {plan.keepingOld.length > 0 && (
            <p className="edit__note muted">
              {plan.keepingOld.join(", ")} will keep pointing at the old commits.
            </p>
          )}
          {plan.signed && (
            <p className="edit__note muted">
              Some of these commits are signed. The signatures are lost unless git signs your
              commits automatically.
            </p>
          )}
          {plan.pushed && (
            <Confirm checked={confirmed.pushed} onChange={(pushed) => confirm({ pushed })}>
              I understand that this rewrites pushed history.
            </Confirm>
          )}
          {plan.pushed && plan.mainBranch && (
            <Confirm checked={confirmed.main} onChange={(main) => confirm({ main })}>
              {`Yes, rewrite ${plan.branch}, even though other work is likely built on it.`}
            </Confirm>
          )}
          {plan.committers.length > 0 && (
            <Confirm
              checked={confirmed.committer}
              onChange={(committer) => confirm({ committer })}
            >
              {`These commits have different committers (${plan.committers.join(", ")}). Record me as committer for all of them. Authors and dates stay.`}
            </Confirm>
          )}
        </>
      )}

      {error && (
        <p className="edit__error selectable" role="alert">
          {error}
        </p>
      )}

      <div className="edit__actions">
        {asking ? (
          <>
            <span className="edit__ask">Rewrite this commit?</span>
            <button className="btn" onClick={() => setAskedAbout("")} disabled={saving}>
              Back
            </button>
            <button className="btn btn--primary" onClick={() => void save()} disabled={!ready}>
              {saving ? "Saving" : "Yes, rewrite"}
            </button>
          </>
        ) : (
          <>
            <button className="link-btn edit__cancel" onClick={onClose} disabled={saving}>
              Cancel
            </button>
            <button
              className="btn"
              onClick={() => check && edit(check.result.stripped)}
              disabled={saving || flagged.length === 0 || check?.of !== message}
            >
              Strip trailers
            </button>
            <button className="btn btn--primary" onClick={() => void save()} disabled={!ready}>
              {saving ? "Saving" : "Save message"}
            </button>
          </>
        )}
      </div>
    </section>
  );
}
