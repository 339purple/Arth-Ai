import { Component, type ReactNode } from "react";

/** Preserve saved data and show a recovery action instead of a blank React root. */
export class AppErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  render() {
    if (this.state.failed) return <main role="alert" className="flex min-h-screen flex-col items-center justify-center gap-4 bg-canvas p-8 text-ink">
      <h1 className="text-xl font-semibold">Arthai couldn’t display this screen</h1>
      <p>Your saved chats and models have not been deleted. Reload to try again; unsent text may be lost.</p>
      <button className="rounded-xl border border-line px-4 py-2" onClick={() => window.location.reload()}>Reload Arthai</button>
    </main>;
    return this.props.children;
  }
}
