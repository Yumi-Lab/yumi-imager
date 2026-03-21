import { useMemo } from "react";
import { useI18n } from "../i18n/useI18n";
import { Loader } from "./Loader";
import type { FlashState } from "../types/flash";

interface FlashProgressProps {
  state: FlashState | null;
  bytesDown: number;
  bytesTotal: number;
  speedBps: number;
  etaSecs: number | null;
  onCancel: () => void;
}

function formatSpeed(bps: number): string {
  if (bps >= 1e6) return `${(bps / 1e6).toFixed(1)} MB/s`;
  if (bps >= 1e3) return `${(bps / 1e3).toFixed(0)} KB/s`;
  return `${bps} B/s`;
}

function formatEta(secs: number | null): string {
  if (secs === null || secs <= 0) return "--:--";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

const STATE_ORDER: FlashState[] = ["downloading", "extracting", "writing", "verifying"];

const CIRCLE_RADIUS = 40;
const CIRCLE_CIRCUMFERENCE = 2 * Math.PI * CIRCLE_RADIUS;

export function FlashProgress({ state, bytesDown, bytesTotal, speedBps, etaSecs, onCancel }: FlashProgressProps) {
  const { t } = useI18n();

  const pct = bytesTotal > 0 ? Math.min(100, Math.round((bytesDown / bytesTotal) * 100)) : 0;
  const isActive = state !== null && state !== "completed" && state !== "failed" && state !== "cancelled";
  const isCompleted = state === "completed";
  const isFailed = state === "failed";

  const strokeDashoffset = CIRCLE_CIRCUMFERENCE - (pct / 100) * CIRCLE_CIRCUMFERENCE;

  const strokeColor = useMemo(() => {
    if (isCompleted) return "#10B981";
    if (isFailed) return "#EF4444";
    const r = Math.round(255 - (pct / 100) * (255 - 16));
    const g = Math.round(107 + (pct / 100) * (185 - 107));
    const b = Math.round(53 + (pct / 100) * (129 - 53));
    return `rgb(${r}, ${g}, ${b})`;
  }, [pct, isCompleted, isFailed]);

  if (!state) {
    return <Loader text={t("loading.default")} />;
  }

  const stateLabel: Record<string, string> = {
    downloading: t("flash.downloading"),
    extracting: t("flash.extracting"),
    writing: t("flash.writing"),
    verifying: t("flash.verifying"),
    completed: t("flash.completed"),
    failed: t("flash.failed"),
    cancelled: t("error.cancelled"),
  };

  return (
    <div className="w-full flex flex-col items-center gap-3 animate-fade-in">
      {/* Circular SVG progress — compact */}
      <div className="relative w-24 h-24">
        <svg viewBox="0 0 100 100" className="w-full h-full" aria-hidden="true">
          <defs>
            <filter id="glow-progress">
              <feGaussianBlur stdDeviation="2.5" result="blur" />
              <feMerge>
                <feMergeNode in="blur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
          </defs>

          <circle cx="50" cy="50" r={CIRCLE_RADIUS} fill="none" stroke="rgba(42, 42, 58, 0.5)" strokeWidth="6" />

          <circle
            cx="50" cy="50" r={CIRCLE_RADIUS}
            fill="none" stroke={strokeColor} strokeWidth="6" strokeLinecap="round"
            strokeDasharray={CIRCLE_CIRCUMFERENCE} strokeDashoffset={strokeDashoffset}
            className="transition-[stroke-dashoffset] duration-300 ease-out"
            style={{ transform: "rotate(-90deg)", transformOrigin: "center" }}
            filter="url(#glow-progress)"
            role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}
          />
        </svg>

        <div className="absolute inset-0 flex flex-col items-center justify-center">
          {isCompleted ? (
            <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="#10B981" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
              <polyline points="20 6 9 17 4 12" />
            </svg>
          ) : isFailed ? (
            <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="#EF4444" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
              <line x1="18" y1="6" x2="6" y2="18" />
              <line x1="6" y1="6" x2="18" y2="18" />
            </svg>
          ) : (
            <span className="text-lg font-bold text-yumi-text tabular-nums">{pct}%</span>
          )}
        </div>
      </div>

      {/* State label */}
      <span className={`text-sm font-medium ${
        isCompleted ? "text-yumi-accent" : isFailed ? "text-yumi-danger" : "text-yumi-text"
      }`}>
        {stateLabel[state] ?? state}
      </span>

      {/* Stage pills — thin bars */}
      <div className="flex items-center gap-1 w-full max-w-[200px]">
        {STATE_ORDER.map((s, i) => {
          const idx = STATE_ORDER.indexOf(state as FlashState);
          const done = i < idx || isCompleted;
          const current = s === state;
          return (
            <div
              key={s}
              className={`flex-1 h-1 rounded-full transition-all duration-300 ${
                done ? "bg-yumi-accent" : current ? "bg-yumi-primary" : "bg-yumi-elevated"
              }`}
            />
          );
        })}
      </div>

      {/* Speed + ETA */}
      {isActive && speedBps > 0 && (
        <div className="flex items-center gap-2 text-[11px] font-mono text-yumi-muted">
          <span>{formatSpeed(speedBps)}</span>
          <span className="opacity-30">|</span>
          <span>{formatEta(etaSecs)}</span>
        </div>
      )}

      {/* Cancel */}
      {isActive && (
        <button
          onClick={onCancel}
          className="text-xs text-yumi-muted hover:text-yumi-danger transition-colors"
        >
          {t("flash.cancel")}
        </button>
      )}
    </div>
  );
}
