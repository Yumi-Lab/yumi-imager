import { useState, useEffect, useCallback } from "react";
import { useI18n } from "../i18n/useI18n";
import type { DiskInfo, OsImage } from "../types/flash";

interface ConfirmFlashModalProps {
  disk: DiskInfo;
  image: OsImage;
  onConfirm: () => void;
  onCancel: () => void;
}

function formatSize(bytes: number): string {
  if (bytes >= 1e12) return `${(bytes / 1e12).toFixed(1)} TB`;
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
  return `${bytes} B`;
}

export function ConfirmFlashModal({ disk, image, onConfirm, onCancel }: ConfirmFlashModalProps) {
  const { t } = useI18n();
  const [entered, setEntered] = useState(false);

  // Trigger entrance animation
  useEffect(() => {
    const raf = requestAnimationFrame(() => setEntered(true));
    return () => cancelAnimationFrame(raf);
  }, []);

  // Close on Escape
  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [onCancel]);

  const handleConfirm = useCallback(() => {
    onConfirm();
  }, [onConfirm]);

  return (
    <div
      className={`fixed inset-0 z-50 flex items-center justify-center transition-all duration-300
                   ${entered ? "bg-black/70 backdrop-blur-xl" : "bg-black/0 backdrop-blur-none"}`}
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-flash-title"
      onClick={(e) => { if (e.target === e.currentTarget) onCancel(); }}
    >
      <div
        className={`glass border-yumi-border/50 rounded-[20px] p-6 w-full max-w-sm mx-4
                     shadow-2xl transition-all duration-300 ease-[cubic-bezier(0.34,1.56,0.64,1)]
                     ${entered ? "opacity-100 scale-100" : "opacity-0 scale-95"}`}
        style={{
          boxShadow: entered
            ? "0 0 60px rgba(255, 107, 53, 0.08), 0 25px 50px rgba(0, 0, 0, 0.5)"
            : "none",
        }}
      >
        {/* Title */}
        <h2 id="confirm-flash-title" className="text-lg font-bold text-yumi-text mb-5 tracking-tight">
          {t("flash.confirm.title")}
        </h2>

        {/* Target info */}
        <div className="space-y-2.5 mb-5">
          <div className="flex justify-between text-sm">
            <span className="text-yumi-muted">{t("flash.confirm.image")}</span>
            <span className="text-yumi-text font-medium truncate ml-2 max-w-[200px]">{image.name}</span>
          </div>
          <div className="flex justify-between text-sm">
            <span className="text-yumi-muted">{t("flash.confirm.device")}</span>
            <span className="text-yumi-text font-medium">{disk.short_name}</span>
          </div>
          <div className="flex justify-between text-sm">
            <span className="text-yumi-muted">{t("flash.confirm.size")}</span>
            <span className="text-yumi-text font-medium">{formatSize(disk.size_bytes)}</span>
          </div>
          {disk.model && (
            <div className="flex justify-between text-sm">
              <span className="text-yumi-muted">{t("flash.confirm.model")}</span>
              <span className="text-yumi-text font-medium">{disk.model}</span>
            </div>
          )}
        </div>

        {/* Warning */}
        <div className={`bg-yumi-danger/10 border border-yumi-danger/30 rounded-card p-3.5 mb-5
                         ${entered ? "animate-shake" : ""}`}>
          <div className="flex items-start gap-2.5">
            <svg className="w-5 h-5 text-yumi-danger flex-shrink-0 mt-0.5 animate-glow-pulse" viewBox="0 0 20 20" fill="currentColor">
              <path fillRule="evenodd" d="M8.485 2.495c.673-1.167 2.357-1.167 3.03 0l6.28 10.875c.673 1.167-.168 2.625-1.516 2.625H3.72c-1.347 0-2.189-1.458-1.515-2.625L8.485 2.495zM10 6a.75.75 0 01.75.75v3.5a.75.75 0 01-1.5 0v-3.5A.75.75 0 0110 6zm0 9a1 1 0 100-2 1 1 0 000 2z" clipRule="evenodd" />
            </svg>
            <p className="text-yumi-danger text-sm font-medium leading-relaxed">
              {t("flash.confirm.warning")}
            </p>
          </div>
        </div>

        {/* Buttons */}
        <div className="flex gap-3">
          <button
            onClick={onCancel}
            className="flex-1 py-2.5 text-sm text-yumi-muted border border-yumi-border rounded-button
                       hover:bg-yumi-elevated hover:text-yumi-text transition-all duration-200
                       focus:outline-none focus:ring-2 focus:ring-yumi-border
                       active:scale-[0.97]"
          >
            {t("flash.cancel")}
          </button>
          <button
            onClick={handleConfirm}
            className="flex-1 py-2.5 text-sm font-semibold rounded-button transition-all duration-200
                       focus:outline-none focus:ring-2
                       bg-gradient-to-r from-yumi-primary to-orange-500 text-white hover:shadow-glow-strong cursor-pointer active:scale-[0.97] focus:ring-yumi-primary/40"
            aria-label={t("flash.confirm.flash_button")}
          >
            {t("flash.confirm.flash_button")}
          </button>
        </div>
      </div>
    </div>
  );
}
