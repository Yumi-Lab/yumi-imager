import { useMemo } from "react";
import { useI18n } from "../i18n/useI18n";
import { Loader } from "./Loader";
import type { FlashState } from "../types/flash";

interface DiskProgress {
  state: string;
  bytesDown: number;
  bytesTotal: number;
  speedBps: number;
  etaSecs: number | null;
}

interface FlashProgressProps {
  state: FlashState | null;
  bytesDown: number;
  bytesTotal: number;
  speedBps: number;
  etaSecs: number | null;
  onCancel: () => void;
  onCancelDisk: (device: string) => void;
  diskProgress: Record<string, DiskProgress>;
}

function formatSpeed(bps: number): string {
  if (bps >= 1e6) return `${(bps / 1e6).toFixed(1)} MB/s`;
  if (bps >= 1e3) return `${(bps / 1e3).toFixed(0)} KB/s`;
  return `${bps} B/s`;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
  if (bytes >= 1e3) return `${(bytes / 1e3).toFixed(0)} KB`;
  return `${bytes} B`;
}

function formatEta(secs: number | null): string {
  if (secs === null || secs <= 0) return "--:--";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

function shortDevice(dev: string): string {
  return dev.replace("/dev/", "");
}

const STATE_LABELS: Record<string, string> = {
  downloading: "DL",
  preparing: "...",
  writing: "W",
  verifying: "V",
};

export function FlashProgress({ state, bytesDown, bytesTotal, speedBps, etaSecs, onCancel, onCancelDisk, diskProgress }: FlashProgressProps) {
  const { t } = useI18n();

  const hasTotal = bytesTotal > 0;
  const pct = hasTotal ? Math.min(100, Math.round((bytesDown / bytesTotal) * 100)) : 0;
  const isActive = state !== null && state !== "completed" && state !== "failed" && state !== "cancelled";
  const isCompleted = state === "completed";
  const isFailed = state === "failed";

  useMemo(() => {}, [pct, isCompleted, isFailed]); // keep hook count stable

  if (!state) {
    return <Loader text={t("loading.default")} />;
  }

  const stateLabel: Record<string, string> = {
    downloading: t("flash.downloading"),
    extracting: t("flash.extracting"),
    preparing: t("flash.preparing"),
    writing: t("flash.writing"),
    verifying: t("flash.verifying"),
    completed: t("flash.completed"),
    failed: t("flash.failed"),
    cancelled: t("error.cancelled"),
  };

  const diskEntries = Object.entries(diskProgress);
  const hasDisks = diskEntries.length > 0;

  return (
    <div className="w-full flex flex-col gap-3 animate-fade-in">
      {/* Global state label */}
      <div className="flex items-center justify-between">
        <span className={`text-sm font-semibold ${
          isCompleted ? "text-yumi-accent" : isFailed ? "text-yumi-danger" : state === "cancelled" ? "text-yumi-muted" : "text-yumi-text"
        }`}>
          {stateLabel[state] ?? state}
        </span>
        {isCompleted && (
          <svg className="w-5 h-5 text-yumi-accent" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
            <polyline points="20 6 9 17 4 12" />
          </svg>
        )}
        {isFailed && (
          <svg className="w-5 h-5 text-yumi-danger" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
            <line x1="18" y1="6" x2="6" y2="18" />
            <line x1="6" y1="6" x2="18" y2="18" />
          </svg>
        )}
      </div>

      {/* Download progress (no device — global) */}
      {!hasDisks && isActive && (
        <div>
          <div className="w-full h-2 rounded-full bg-yumi-elevated overflow-hidden">
            <div
              className="h-full rounded-full transition-all duration-300 ease-out bg-yumi-primary"
              style={{ width: hasTotal ? `${pct}%` : "100%", animation: hasTotal ? undefined : "pulse 1.5s ease-in-out infinite" }}
            />
          </div>
          {(speedBps > 0 || bytesDown > 0) && (
            <div className="flex items-center gap-2 text-[11px] font-mono text-yumi-muted mt-1.5">
              {bytesDown > 0 && <span>{formatBytes(bytesDown)}</span>}
              {speedBps > 0 && <><span className="opacity-30">|</span><span>{formatSpeed(speedBps)}</span></>}
              {etaSecs !== null && etaSecs > 0 && <><span className="opacity-30">|</span><span>{formatEta(etaSecs)}</span></>}
            </div>
          )}
        </div>
      )}

      {/* Per-disk progress bars */}
      {hasDisks && (
        <div className="flex flex-col gap-2">
          {diskEntries.map(([dev, dp]) => {
            const dpPct = dp.bytesTotal > 0 ? Math.min(100, Math.round((dp.bytesDown / dp.bytesTotal) * 100)) : 0;
            const barColor = dp.state === "verifying" ? "#8B5CF6" : "#FF6B35";
            return (
              <div key={dev}>
                <div className="flex items-center justify-between mb-1">
                  <div className="flex items-center gap-1.5">
                    <span className="text-[11px] font-semibold text-yumi-text">{shortDevice(dev)}</span>
                    <span className="text-[10px] font-medium px-1.5 py-0.5 rounded-full bg-yumi-elevated text-yumi-muted">
                      {STATE_LABELS[dp.state] ?? dp.state}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 text-[10px] font-mono text-yumi-muted">
                    {dp.bytesTotal > 0 && <span>{dpPct}%</span>}
                    {dp.speedBps > 0 && <span>{formatSpeed(dp.speedBps)}</span>}
                    {dp.etaSecs !== null && dp.etaSecs > 0 && <span>{formatEta(dp.etaSecs)}</span>}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <div className="flex-1 h-1.5 rounded-full bg-yumi-elevated overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all duration-300 ease-out"
                      style={{
                        width: dp.bytesTotal > 0 ? `${dpPct}%` : "100%",
                        backgroundColor: barColor,
                        animation: dp.bytesTotal > 0 ? undefined : "pulse 1.5s ease-in-out infinite",
                      }}
                    />
                  </div>
                  <button
                    onClick={() => onCancelDisk(dev)}
                    className="shrink-0 text-[10px] text-yumi-muted hover:text-yumi-danger transition-colors"
                  >
                    {dp.state === "verifying" ? "skip" : "✕"}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Cancel */}
      {isActive && (
        <button
          onClick={onCancel}
          className="self-start text-xs text-yumi-muted hover:text-yumi-danger transition-colors"
        >
          {state === "verifying" ? t("flash.skip_verify") : t("flash.cancel")}
        </button>
      )}
    </div>
  );
}
