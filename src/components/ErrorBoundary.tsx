import { Component, type ReactNode } from "react";
import { useRouter } from "../state/router";

interface State {
  error: Error | null;
}

/** Keeps the title bar usable when a screen fails to draw. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  private leave = () => {
    this.setState({ error: null });
    useRouter.getState().go({ screen: "map" });
  };

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="crash">
        <div className="card card--raised empty-state" role="alert">
          <h2 className="card__title">This tunnel caved in</h2>
          <p className="muted">Warren could not draw this screen. Your repos are not affected.</p>
          <p className="mono selectable">{error.message}</p>
          <button className="btn btn--primary" onClick={this.leave}>
            Back to burrow map
          </button>
        </div>
      </div>
    );
  }
}
