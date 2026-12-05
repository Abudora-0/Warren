import { fileLabel, pathsFor, statusOf, tickOf, tickOfAll } from "../lib/changes";
import { plural } from "../lib/format";
import { moveFocus } from "../lib/keys";
import type { ChangedFile } from "../model";
import { useDetail } from "../state/detail";
import { Checkbox } from "./Checkbox";
import { FileStatusMark } from "./FileStatus";
import "./ChangedFiles.css";

/** Enough to read; the rest still count towards "stage all". */
const SHOWN = 300;

interface Props {
  files: ChangedFile[];
  selected?: string;
  onSelect: (file: ChangedFile) => void;
}

/** Changed files, each with a tick for whether it is staged. */
export function ChangedFiles({ files, selected, onSelect }: Props) {
  const { busy, setStaged } = useDetail();
  const apply = (chosen: ChangedFile[], staging: boolean) =>
    void setStaged(pathsFor(chosen, staging), staging);
  const all = tickOfAll(files);

  return (
    <div className="changed">
      <label className="changed__all">
        <Checkbox
          tick={all}
          label="Stage all files"
          disabled={busy || files.some((file) => file.unstaged === "U")}
          onChange={(staging) => apply(files, staging)}
        />
        <span className="muted">{all === "all" ? "Unstage all" : "Stage all"}</span>
      </label>
      <ul className="changed__list" onKeyDown={moveFocus(".changed__file")}>
        {files.slice(0, SHOWN).map((file) => (
          <li key={file.path}>
            <Checkbox
              tick={tickOf(file)}
              label={`Stage ${file.path}`}
              // Ticking a conflicted file would mark it resolved.
              disabled={busy || file.unstaged === "U"}
              onChange={(staging) => apply([file], staging)}
            />
            <button
              type="button"
              className="changed__file"
              aria-pressed={file.path === selected}
              title={fileLabel(file)}
              onClick={() => onSelect(file)}
            >
              <FileStatusMark status={statusOf(file)} />
              <span className="mono">{fileLabel(file)}</span>
            </button>
          </li>
        ))}
      </ul>
      {files.length > SHOWN && (
        <p className="muted changed__more">and {plural(files.length - SHOWN, "more file")}</p>
      )}
    </div>
  );
}
