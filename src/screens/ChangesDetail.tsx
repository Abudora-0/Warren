import { useState } from "react";
import { BackButton } from "../components/BackButton";
import { ChangedFiles } from "../components/ChangedFiles";
import { DetailNotices } from "../components/DetailNotices";
import { DiffPanel } from "../components/DiffPanel";
import { HistoryAside } from "../components/HistoryAside";
import { RepoGone } from "../components/RepoGone";
import { Segmented } from "../components/Segmented";
import { fileLabel } from "../lib/changes";
import { plural } from "../lib/format";
import { UNCOMMITTED } from "../lib/timeline";
import type { ChangedFile, DiffSpec } from "../model";
import { useDetail } from "../state/detail";
import { useRepos } from "../state/repos";
import { useRouter } from "../state/router";
import "./Detail.css";

type Side = "unstaged" | "staged";

const SIDES = [
  { value: "unstaged", label: "Not staged" },
  { value: "staged", label: "Staged" },
] as const;

function specFor({ path, oldPath, unstaged }: ChangedFile, side: Side): DiffSpec {
  if (side === "staged") return { kind: "staged", path, oldPath };
  return { kind: unstaged === "?" ? "untracked" : "unstaged", path };
}

function FileDiff({ repoId, file }: { repoId: string; file: ChangedFile }) {
  const revision = useDetail((s) => s.revision);
  const [chosen, setChosen] = useState<Side>("unstaged");
  const both = file.staged !== null && file.unstaged !== null;
  const only: Side = file.unstaged ? "unstaged" : "staged";
  const side = both ? chosen : only;

  return (
    <>
      <div className="files__bar">
        <span className="mono selectable">{fileLabel(file)}</span>
        {both ? (
          <Segmented label="Which changes" options={SIDES} value={side} onChange={setChosen} />
        ) : (
          <span className="muted">{side === "staged" ? "Staged" : "Not staged"}</span>
        )}
      </div>
      {file.unstaged === "U" ? (
        <p className="diff__note muted">This file has a merge conflict. Resolve it in your editor.</p>
      ) : (
        <DiffPanel repoId={repoId} spec={specFor(file, side)} revision={revision} />
      )}
    </>
  );
}

export function ChangesDetail({ repoId, path }: { repoId: string; path?: string }) {
  const go = useRouter((s) => s.go);
  const repo = useRepos((s) => s.repos.find((item) => item.id === repoId));
  const changes = useDetail((s) => s.changes);
  const unread = useDetail((s) => s.changesError !== null);

  if (!repo) return <RepoGone />;

  const files = changes?.files ?? [];
  const file = files.find((item) => item.path === path) ?? files[0];

  return (
    <>
      <HistoryAside repo={repo} selectedId={UNCOMMITTED} />
      <div className="detail">
        <BackButton />
        <header className="detail__header">
          <div>
            <h1 className="detail__title">Uncommitted changes</h1>
            <p className="muted detail__meta">
              {changes
                ? plural(files.length, "file")
                : unread
                  ? "The changes could not be read."
                  : "Looking for changes"}
            </p>
          </div>
          <div className="detail__actions">
            <button className="btn btn--cta" onClick={() => go({ screen: "repo", repoId })}>
              Write the commit
            </button>
          </div>
        </header>
        <DetailNotices />
        {file ? (
          <section className="files">
            <div className="files__side">
              <ChangedFiles
                files={files}
                selected={file.path}
                onSelect={(item) => go({ screen: "changes", repoId, path: item.path })}
              />
            </div>
            <div className="files__main">
              <FileDiff key={file.path} repoId={repoId} file={file} />
            </div>
          </section>
        ) : (
          changes && (
            <div className="card empty-state">
              <h2 className="card__title">All tidy</h2>
              <p className="muted">Nothing is waiting to be committed.</p>
            </div>
          )
        )}
      </div>
    </>
  );
}
