import { historyItems, UNCOMMITTED } from "../lib/timeline";
import type { Repo } from "../model";
import { useCi } from "../state/ci";
import { useDetail } from "../state/detail";
import { useRouter } from "../state/router";
import { Timeline } from "./Timeline";

export function History({ repo, selectedId }: { repo: Repo; selectedId?: string }) {
  const go = useRouter((s) => s.go);
  const { commits, changes, hasMore, historyError, loadMore } = useDetail();
  const report = useCi((s) => s.reports[repo.id]);

  if (!commits) {
    return (
      <p className="muted" role="status">
        {historyError ? "The history could not be read." : "Reading history"}
      </p>
    );
  }

  const items = historyItems(commits, repo.headSha, changes?.files.length ?? 0, report);
  if (items.length === 0) return <p className="muted">No commits yet.</p>;

  return (
    <>
      <Timeline
        items={items}
        selectedId={selectedId}
        onSelect={({ id }) =>
          go(
            id === UNCOMMITTED
              ? { screen: "changes", repoId: repo.id }
              : { screen: "commit", repoId: repo.id, sha: id },
          )
        }
      />
      {hasMore && (
        <button className="btn" onClick={() => void loadMore()}>
          Load older commits
        </button>
      )}
    </>
  );
}
