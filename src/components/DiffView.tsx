import type { Hunk, LineKind } from "../model";
import "./DiffView.css";

const MARKS: Record<LineKind, string> = { add: "+", del: "-", ctx: " " };

export function DiffView({ hunks }: { hunks: Hunk[] }) {
  return (
    <div className="diff__body">
      {hunks.map((hunk, index) => (
        <div key={index}>
          <div className="diff__header">{hunk.header}</div>
          {hunk.lines.map((line, row) => (
            <div key={row} className={`diff__line diff__line--${line.kind}`}>
              <span className="diff__no">{line.newNo ?? line.oldNo}</span>
              <span className="diff__text">
                {MARKS[line.kind]} {line.text}
              </span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
