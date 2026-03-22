import { useState } from "react";
import { useI18n } from "../i18n/useI18n";
import { Loader } from "./Loader";
import type { DiskInfo } from "../types/flash";

interface DiskSelectorProps {
  disks: DiskInfo[];
  loading: boolean;
  onFlash: (disks: DiskInfo[]) => void;
  onRefresh: () => void;
}

function formatSize(bytes: number): string {
  if (bytes >= 1e12) return `${(bytes / 1e12).toFixed(1)} TB`;
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
  return `${bytes} B`;
}

/** Capacity usage ratio for visual bar (assumes typical SD max 512 GB) */
function capacityRatio(bytes: number): number {
  const max = 512e9;
  return Math.min(bytes / max, 1);
}

function capacityColor(ratio: number): string {
  if (ratio < 0.5) return "bg-yumi-accent";
  if (ratio < 0.8) return "bg-amber-500";
  return "bg-yumi-danger";
}

function diskType(devicePath: string, model: string): "sd" | "usb" {
  const lower = `${devicePath} ${model}`.toLowerCase();
  if (lower.includes("usb") || lower.includes("flash")) return "usb";
  return "sd";
}

/* ── SD card SVG icon ── */
function SdCardIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M18 4H9L4 9v11a2 2 0 002 2h12a2 2 0 002-2V6a2 2 0 00-2-2z" />
      <line x1="9" y1="2" x2="9" y2="7" />
      <line x1="12" y1="2" x2="12" y2="5" />
      <line x1="15" y1="2" x2="15" y2="5" />
    </svg>
  );
}

/* ── USB icon ── */
function UsbIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M12 18V6" />
      <path d="M8 10l4-4 4 4" />
      <circle cx="12" cy="20" r="2" />
      <path d="M16 14l-2-2" />
      <path d="M8 14l2-2" />
      <circle cx="16" cy="16" r="1" />
      <circle cx="8" cy="16" r="1" />
    </svg>
  );
}

/* ── Empty state icon ── */
function EmptyDiskIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 48 48"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M36 8H18L8 18v22a4 4 0 004 4h24a4 4 0 004-4V12a4 4 0 00-4-4z" />
      <line x1="18" y1="4" x2="18" y2="14" />
      <line x1="24" y1="4" x2="24" y2="10" />
      <line x1="30" y1="4" x2="30" y2="10" />
      <line x1="18" y1="28" x2="30" y2="28" />
      <line x1="24" y1="22" x2="24" y2="34" />
    </svg>
  );
}

/* ── Refresh icon ── */
function RefreshIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <polyline points="23 4 23 10 17 10" />
      <path d="M20.49 15a9 9 0 11-2.12-9.36L23 10" />
    </svg>
  );
}

export function DiskSelector({ disks, loading, onFlash, onRefresh }: DiskSelectorProps) {
  const { t } = useI18n();
  const [refreshHover, setRefreshHover] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  const toggleDisk = (devicePath: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(devicePath)) next.delete(devicePath);
      else next.add(devicePath);
      return next;
    });
  };

  const handleFlash = () => {
    const selectedDisks = disks.filter((d) => selected.has(d.device_path));
    if (selectedDisks.length > 0) onFlash(selectedDisks);
  };

  if (loading) {
    return <Loader text={t("loading.detecting_disks")} />;
  }

  return (
    <div className="w-full space-y-3">
      {disks.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-10 animate-fade-in">
          <EmptyDiskIcon className="w-16 h-16 text-yumi-muted mb-4" />
          <p className="text-yumi-muted text-sm font-medium">{t("sd.no_disk")}</p>
          <p className="text-yumi-muted/60 text-xs mt-1">{t("sd.no_disk_hint")}</p>
        </div>
      ) : (
        disks.map((disk) => {
          const ratio = capacityRatio(disk.size_bytes);
          const type = diskType(disk.device_path, disk.model);
          const barColor = capacityColor(ratio);
          const checked = selected.has(disk.device_path);

          return (
            <button
              key={disk.device_path}
              onClick={() => toggleDisk(disk.device_path)}
              className={`group w-full glass rounded-card p-4 text-left cursor-pointer
                         transition-all duration-200
                         focus:outline-none focus:ring-2 focus:ring-yumi-primary/50 focus:ring-offset-2 focus:ring-offset-yumi-bg
                         active:scale-[0.98]
                         ${checked
                           ? "border-yumi-primary/60 shadow-glow scale-[1.01]"
                           : "hover:shadow-glow hover:border-yumi-primary/40 hover:scale-[1.02]"}`}
              aria-label={`${disk.short_name} ${formatSize(disk.size_bytes)}`}
            >
              <div className="flex items-center gap-3">
                {/* Checkbox */}
                <div className={`shrink-0 w-5 h-5 rounded border-2 flex items-center justify-center transition-all duration-200
                                ${checked
                                  ? "bg-yumi-primary border-yumi-primary"
                                  : "border-yumi-border group-hover:border-yumi-muted"}`}>
                  {checked && (
                    <svg className="w-3 h-3 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round">
                      <polyline points="20 6 9 17 4 12" />
                    </svg>
                  )}
                </div>

                {/* Icon */}
                <div className="shrink-0 w-10 h-10 flex items-center justify-center rounded-xl bg-yumi-elevated/80 border border-yumi-border/50 group-hover:border-yumi-primary/30 transition-colors">
                  {type === "usb" ? (
                    <UsbIcon className="w-5 h-5 text-yumi-muted group-hover:text-yumi-primary transition-colors" />
                  ) : (
                    <SdCardIcon className="w-5 h-5 text-yumi-muted group-hover:text-yumi-primary transition-colors" />
                  )}
                </div>

                {/* Content */}
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-semibold text-yumi-text truncate">
                      {disk.short_name}
                    </span>
                    <span className="shrink-0 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider rounded-full bg-yumi-elevated border border-yumi-border/50 text-yumi-muted">
                      {t(type === "usb" ? "sd.type_usb" : "sd.type_sd")}
                    </span>
                    {disk.model && (
                      <span className="text-xs text-yumi-muted truncate">{disk.model}</span>
                    )}
                    {disk.size_warning && (
                      <span className="shrink-0 px-2 py-0.5 text-[10px] font-semibold rounded-full bg-yumi-danger/10 border border-yumi-danger/30 text-yumi-danger animate-glow-pulse">
                        {t("sd.size_warning")}
                      </span>
                    )}
                  </div>
                  <div className="mt-2 flex items-center gap-2">
                    <div className="flex-1 h-1.5 rounded-full bg-yumi-elevated overflow-hidden">
                      <div
                        className={`h-full rounded-full transition-all duration-500 ${barColor}`}
                        style={{ width: `${Math.max(ratio * 100, 2)}%` }}
                      />
                    </div>
                    <span className="shrink-0 text-xs font-mono text-yumi-muted">
                      {formatSize(disk.size_bytes)}
                    </span>
                  </div>
                </div>
              </div>
            </button>
          );
        })
      )}

      {/* Flash button — visible when disks are selected */}
      {selected.size > 0 && (
        <button
          onClick={handleFlash}
          className="w-full py-3 text-sm font-semibold rounded-button
                     bg-gradient-to-r from-yumi-primary to-orange-500 text-white
                     hover:shadow-glow-strong active:scale-[0.97]
                     transition-all duration-200
                     focus:outline-none focus:ring-2 focus:ring-yumi-primary/40"
        >
          {t("flash.start")} ({selected.size})
        </button>
      )}

      {/* Refresh button */}
      <button
        onClick={onRefresh}
        onMouseEnter={() => setRefreshHover(true)}
        onMouseLeave={() => setRefreshHover(false)}
        className="w-full flex items-center justify-center gap-2 py-2.5 text-sm text-yumi-muted
                   hover:text-yumi-text transition-colors rounded-button
                   focus:outline-none focus:ring-2 focus:ring-yumi-primary/50 focus:ring-offset-2 focus:ring-offset-yumi-bg"
        aria-label={t("sd.refresh")}
      >
        <RefreshIcon
          className={`w-4 h-4 transition-transform duration-300 ${refreshHover ? "rotate-180" : ""}`}
        />
        {t("sd.refresh")}
      </button>
    </div>
  );
}
