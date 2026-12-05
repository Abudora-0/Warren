import "./Timeline.css";

export interface TimelineItem {
  id: string;
  title: string;
  meta: string;
  kind: "uncommitted" | "head" | "commit";
}

interface Props {
  items: TimelineItem[];
  selectedId?: string;
  onSelect: (item: TimelineItem) => void;
}

export function Timeline({ items, selectedId, onSelect }: Props) {
  return (
    <ol className="timeline">
      {items.map((item) => (
        <li key={item.id} className="timeline__item">
          <span className={`timeline__node timeline__node--${item.kind}`} aria-hidden="true" />
          <button
            className="timeline__entry"
            aria-current={item.id === selectedId ? "true" : undefined}
            onClick={() => onSelect(item)}
          >
            <span className="timeline__title">{item.title}</span>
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
