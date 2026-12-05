import type { Repo } from "../model";
import { History } from "./History";

export function HistoryAside({ repo, selectedId }: { repo: Repo; selectedId: string }) {
  return (
    <aside className="history-aside">
      <h2 className="section-label">History</h2>
      <History repo={repo} selectedId={selectedId} />
    </aside>
  );
}
