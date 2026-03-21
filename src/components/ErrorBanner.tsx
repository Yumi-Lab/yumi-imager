import { useI18n } from "../i18n/useI18n";

interface ErrorBannerProps {
  errorKey: string;
  onDismiss: () => void;
}

/** Map backend error strings to i18n keys. Returns raw message prefixed with "raw:" if no i18n match. */
export function mapErrorToKey(errorMsg: string): string {
  const msg = errorMsg.toLowerCase();
  if (msg.includes("elevation cancelled") || msg.includes("user canceled")) return "error.permission";
  if (msg.includes("not found") || msg.includes("removed") || msg.includes("disk_not_found")) return "error.disk_not_found";
  if (msg.includes("download") || msg.includes("network") || msg.includes("reqwest")) return "error.download_failed";
  if (msg.includes("checksum") || msg.includes("hash") || msg.includes("corrupted")) return "error.checksum_mismatch";
  if (msg.includes("extract")) return "error.extraction_failed";
  if (msg.includes("unsupported") || msg.includes("format")) return "error.unsupported_format";
  if (msg.includes("cancel")) return "error.cancelled";
  if (msg.includes("too large") || msg.includes("512")) return "error.disk_too_large";
  if (msg.includes("system disk")) return "error.system_disk";
  // For sidecar/write errors, show the raw message for debugging
  return `raw:${errorMsg}`;
}

export function ErrorBanner({ errorKey, onDismiss }: ErrorBannerProps) {
  const { t } = useI18n();

  return (
    <div
      className="w-full max-w-md bg-yumi-danger/5 backdrop-blur-xl border border-yumi-danger/20
                 rounded-card p-3 flex items-center justify-between
                 animate-slide-down"
      role="alert"
    >
      <div className="flex items-center gap-2">
        <svg
          className="w-5 h-5 text-yumi-danger shrink-0 animate-glow-pulse"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="10" />
          <line x1="12" y1="8" x2="12" y2="12" />
          <line x1="12" y1="16" x2="12.01" y2="16" />
        </svg>
        <span className="text-sm text-yumi-danger">{errorKey.startsWith("raw:") ? errorKey.slice(4) : t(errorKey)}</span>
      </div>
      <button
        onClick={onDismiss}
        className="text-yumi-danger/60 hover:text-yumi-danger hover:scale-110
                   transition-all duration-200 p-1
                   focus:outline-none focus:ring-2 focus:ring-yumi-danger/40 rounded-button"
        aria-label={t("error.dismiss")}
      >
        <svg
          className="w-4 h-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <line x1="18" y1="6" x2="6" y2="18" />
          <line x1="6" y1="6" x2="18" y2="18" />
        </svg>
      </button>
    </div>
  );
}
