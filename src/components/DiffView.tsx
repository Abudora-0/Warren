import type { DiffLine, Hunk } from "../model";
import "./DiffView.css";

const MARKS: Record<DiffLine["kind"], string> = { add: "+", del: "-", ctx: " " };

export function DiffView({ hunks }: { hunks: Hunk[] }) {
  return (
    <div className="diff selectable">
      <div className="diff__body">
        {hunks.map((hunk) => (
          <div key={hunk.header}>
            <div className="diff__header">{hunk.header}</div>
            {hunk.lines.map((line) => (
              <div key={`${line.kind}-${line.oldNo}-${line.newNo}`} className={`diff__line diff__line--${line.kind}`}>
                <span className="diff__no">{line.newNo ?? line.oldNo}</span>
                <span className="diff__text">
                  {MARKS[line.kind]} {line.text}
                </span>
              </div>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
