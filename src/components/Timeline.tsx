import { useEffect, useRef } from "react";
import { moveFocus } from "../lib/keys";
import type { CiState } from "../model";
import { CiBadge } from "./Ci";
import "./Timeline.css";

export interface TimelineItem {
  id: string;
  title: string;
  meta: string;
  kind: "uncommitted" | "head" | "commit";
  /** What CI said about the commit, if anything. */
  ci?: CiState | null;
}

interface Props {
  items: TimelineItem[];
  selectedId?: string;
  onSelect: (item: TimelineItem) => void;
}

/** Set when an entry is opened by key, so the screen it leads to can keep focus on it. */
let openedByKey = false;

export function Timeline({ items, selectedId, onSelect }: Props) {
  const list = useRef<HTMLOListElement>(null);

  useEffect(() => {
    const current = list.current?.querySelector<HTMLElement>("[aria-current]");
    if (!openedByKey || !current) return;
    openedByKey = false;
    current.focus();
  }, [selectedId]);

  return (
    <ol ref={list} className="timeline" onKeyDown={moveFocus(".timeline__entry")}>
      {items.map((item) => (
        <li key={item.id} className="timeline__item">
          <span className={`timeline__node timeline__node--${item.kind}`} aria-hidden="true" />
          <button
            className="timeline__entry"
            aria-current={item.id === selectedId ? "true" : undefined}
            onClick={(event) => {
              // Enter and Space click without a pointer, so there is no click count.
              openedByKey = event.detail === 0;
              onSelect(item);
            }}
          >
            <span className="timeline__title">{item.title}</span>
            {item.ci && <CiBadge state={item.ci} />}
            <span className="mono muted">
              {item.meta}
              {item.kind === "head" && " · HEAD"}
            </span>
          </button>
        </li>
      ))}
    </ol>
  );
}
