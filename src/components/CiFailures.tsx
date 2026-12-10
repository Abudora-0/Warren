import { useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../lib/ipc";
import type { CiCheck } from "../model";
import { useSettings } from "../state/settings";

interface Log {
  job: string;
  text?: string;
  error?: string;
}

/** The checks that failed. GitHub Actions ones can show their log here and be run again. */
export function CiFailures({ repoId, checks, onRerun }: { repoId: string; checks: CiCheck[]; onRerun: () => void }) {
  const offline = useSettings((s) => s.settings.offline);
  const [log, setLog] = useState<Log | null>(null);
  const [rerun, setRerun] = useState<Record<string, string>>({});
  const box = useRef<HTMLPreElement>(null);

  // What broke is at the end of a log, so it opens there.
  useEffect(() => {
    if (box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [log?.text]);

  const toggle = async (job: string) => {
    if (log?.job === job) return setLog(null);
    setLog({ job });
    let next: Log;
    try {
      next = { job, text: await api.ciLog(repoId, job) };
    } catch (error) {
      next = { job, error: errorMessage(error) };
    }
    // Another log may have been opened, or this one closed, while it was on its way.
    setLog((current) => (current?.job === job ? next : current));
  };

  const again = async (run: string) => {
    setRerun((all) => ({ ...all, [run]: "Asking GitHub" }));
    try {
      await api.ciRerun(repoId, run);
      setRerun((all) => ({ ...all, [run]: "Running again" }));
      onRerun();
    } catch (error) {
      setRerun((all) => ({ ...all, [run]: errorMessage(error) }));
    }
  };

  const title = offline ? "Working offline." : undefined;
  return (
    <ul className="ci__failing">
      {checks.map(({ name, job, run }, index) => (
        <li key={job ?? `${name}/${index}`}>
          <div className="ci__failed">
            <span className="selectable">{name}</span>
            {job && (
              <button
                className="link-btn"
                disabled={offline}
                title={title}
                aria-expanded={log?.job === job}
                onClick={() => void toggle(job)}
              >
                {log?.job === job ? "Hide log" : "Show log"}
              </button>
            )}
            {/* One button for each run, since it runs every failed job in it. */}
            {run && checks.findIndex((check) => check.run === run) === index && (
              <button
                className="link-btn"
                disabled={offline || rerun[run] === "Asking GitHub" || rerun[run] === "Running again"}
                title={title}
                onClick={() => void again(run)}
              >
                Re-run failed jobs
              </button>
            )}
            {run && rerun[run] && (
              <span className="muted" role="status">
                {rerun[run]}
              </span>
            )}
          </div>
          {job && log?.job === job && (
            <pre ref={box} className="ci__log mono selectable" tabIndex={0}>
              {log.error ?? log.text ?? "Fetching the log"}
            </pre>
          )}
        </li>
      ))}
    </ul>
  );
}
