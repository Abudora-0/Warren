import { useRouter } from "../state/router";

export function RepoGone() {
  const go = useRouter((s) => s.go);

  return (
    <div className="detail">
      <div className="card empty-state">
        <h2 className="card__title">This repo is gone</h2>
        <p className="muted">Its folder was moved or deleted.</p>
        <button className="btn" onClick={() => go({ screen: "map" })}>
          Back to burrow map
        </button>
      </div>
    </div>
  );
}
