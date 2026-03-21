import { Component, type ReactNode } from "react";

interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
  error: string;
}

export class ErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = { hasError: false, error: "" };
  }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error: error.message };
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="min-h-screen flex flex-col items-center justify-center p-8 bg-yumi-bg text-yumi-text">
          <svg className="w-16 h-16 text-yumi-danger mb-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
            <circle cx="12" cy="12" r="10" />
            <line x1="15" y1="9" x2="9" y2="15" />
            <line x1="9" y1="9" x2="15" y2="15" />
          </svg>
          <h2 className="text-lg font-bold mb-2">Something went wrong</h2>
          <p className="text-sm text-yumi-muted mb-4 text-center max-w-sm">{this.state.error}</p>
          <button
            onClick={() => window.location.reload()}
            className="px-6 py-2 bg-yumi-primary text-white rounded-button text-sm font-medium hover:shadow-glow transition-all"
          >
            Reload
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}
