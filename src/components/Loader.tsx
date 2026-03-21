import { useI18n } from "../i18n/useI18n";

interface LoaderProps {
  mode?: "spinner" | "skeleton";
  text?: string;
  className?: string;
}

export function Loader({ mode = "spinner", text, className = "" }: LoaderProps) {
  const { t } = useI18n();
  const label = text ?? t("loading.default");
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  if (mode === "skeleton") {
    return (
      <div className={`space-y-3 w-full animate-fade-in ${className}`}>
        {[1, 2, 3].map((i) => (
          <div
            key={i}
            className={`h-14 rounded-card bg-yumi-elevated relative overflow-hidden ${
              prefersReduced ? "opacity-50" : ""
            }`}
          >
            {!prefersReduced && <div className="shimmer-bg absolute inset-0" />}
          </div>
        ))}
      </div>
    );
  }

  if (prefersReduced) {
    return (
      <div className={`flex items-center justify-center py-6 ${className}`}>
        <span className="text-yumi-muted text-sm">{label}</span>
      </div>
    );
  }

  return (
    <div className={`flex flex-col items-center justify-center py-6 gap-3 glass rounded-card animate-fade-in ${className}`}>
      <svg
        className="h-10 w-10 animate-spin"
        viewBox="0 0 48 48"
        fill="none"
        role="status"
        aria-label={label}
      >
        <defs>
          <linearGradient id="loader-gradient" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="#FF6B35" stopOpacity="0" />
            <stop offset="50%" stopColor="#FF6B35" stopOpacity="0.6" />
            <stop offset="100%" stopColor="#FF6B35" stopOpacity="1" />
          </linearGradient>
        </defs>
        {/* Background track */}
        <circle
          cx="24"
          cy="24"
          r="20"
          stroke="rgba(42, 42, 58, 0.4)"
          strokeWidth="3"
          fill="none"
        />
        {/* Gradient arc */}
        <circle
          cx="24"
          cy="24"
          r="20"
          stroke="url(#loader-gradient)"
          strokeWidth="3"
          fill="none"
          strokeLinecap="round"
          strokeDasharray="94 32"
        />
      </svg>
      <span className="text-yumi-muted text-sm">{label}</span>
    </div>
  );
}
