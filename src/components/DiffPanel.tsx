import { useEffect, useState } from "react";
import { plural } from "../lib/format";
import { api, errorMessage } from "../lib/ipc";
import type { Diff, DiffSpec } from "../model";
import { DiffView } from "./DiffView";

interface Props {
  repoId: string;
  spec: DiffSpec;
  /** Changing this reads the same diff again. */
  revision?: number;
}

interface Loaded {
  key: string;
  diff?: Diff;
  error?: string;
}

/** One file's diff, read when it is shown. */
export function DiffPanel({ repoId, spec, revision = 0 }: Props) {
  const key = JSON.stringify([repoId, spec]);
  const [fullKey, setFullKey] = useState("");
  const full = fullKey === key;
  const [loaded, setLoaded] = useState<Loaded>({ key: "" });
  const [attempt, setAttempt] = useState(0);

  // `key` stands for the repo and spec.
  useEffect(() => {
    let current = true;
    api.getDiff(repoId, spec, full).then(
      (diff) => current && setLoaded({ key, diff }),
      (error) => current && setLoaded({ key, error: errorMessage(error) }),
    );
    return () => {
      current = false;
    };
  }, [key, full, revision, attempt]);

  // While the same file reloads, the old text stays to avoid a flash.
  const { diff, error }: Partial<Loaded> = loaded.key === key ? loaded : {};
  const showAll = (
    <button className="link-btn" onClick={() => setFullKey(key)}>
      Show anyway
    </button>
  );

  const message = () => {
    if (error) {
      return (
        <>
          {error}{" "}
          <button className="link-btn" onClick={() => setAttempt(attempt + 1)}>
            Try again
          </button>
        </>
      );
    }
    if (!diff) return "Reading the diff";
    if (diff.binary) return "Binary file";
    if (diff.tooLarge) return <>This file is very large. {showAll}</>;
    if (diff.hunks.length === 0) return "No lines changed. The file may be empty or just renamed.";
    return null;
  };
  const note = message();

  return (
    <div className="diff selectable">
      {note !== null ? (
        <p className="diff__note muted">{note}</p>
      ) : (
        diff && (
          <>
            <DiffView hunks={diff.hunks} />
            {diff.hiddenLines > 0 && (
              <p className="diff__note muted">
                {plural(diff.hiddenLines, "more line")} hidden. {showAll}
              </p>
            )}
          </>
        )
      )}
    </div>
  );
}
