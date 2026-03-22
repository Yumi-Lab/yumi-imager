import { useRef, useEffect, useState, type ReactNode } from "react";
import { useI18n } from "../i18n/useI18n";

export type StepId = "board" | "os" | "sd" | "flash";
export type StepStatus = "active" | "completed" | "pending";

export interface TimelineStep {
  id: StepId;
  titleKey: string;
  status: StepStatus;
  summary?: string;
  content: ReactNode;
}

interface TimelineProps {
  steps: TimelineStep[];
  onEdit: (stepId: StepId) => void;
}

const STEP_ICONS: Record<StepId, ReactNode> = {
  board: (
    // CPU / processor icon
    <svg className="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <rect x="6" y="6" width="12" height="12" rx="1.5" />
      <rect x="9" y="9" width="6" height="6" rx="1" />
      <path d="M9 1v3M15 1v3M9 20v3M15 20v3" />
      <path d="M1 9h3M1 15h3M20 9h3M20 15h3" />
    </svg>
  ),
  os: (
    // Circle with cross — original style
    <svg className="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="10" />
      <path d="M8 12h8M12 8v8" />
    </svg>
  ),
  sd: (
    // Micro SD card — MDI icon (Apache 2.0)
    <svg className="w-5 h-5" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true" style={{ transform: "rotate(180deg) scale(1.1)" }}>
      <path d="M8 2a2 2 0 0 0-2 2v7l-2 2v7a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2zm1 2h2v4H9zm3 0h2v4h-2zm3 0h2v4h-2z" />
    </svg>
  ),
  flash: (
    // Lightning bolt
    <svg className="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2" />
    </svg>
  ),
};

export function Timeline({ steps, onEdit }: TimelineProps) {
  const { t } = useI18n();
  const activeRef = useRef<HTMLDivElement>(null);
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const [revealedSteps, setRevealedSteps] = useState<Set<StepId>>(() => {
    const initial = new Set<StepId>();
    for (const s of steps) {
      if (s.status === "active") initial.add(s.id);
    }
    return initial;
  });

  useEffect(() => {
    const activeStep = steps.find((s) => s.status === "active");
    if (activeStep && !revealedSteps.has(activeStep.id)) {
      const timer = setTimeout(() => {
        setRevealedSteps((prev) => new Set(prev).add(activeStep.id));
      }, 30);
      return () => clearTimeout(timer);
    }
  }, [steps, revealedSteps]);

  useEffect(() => {
    if (activeRef.current) {
      activeRef.current.scrollIntoView({ behavior: prefersReduced ? "auto" : "smooth", block: "nearest" });
    }
  }, [steps, prefersReduced]);

  return (
    <div className="w-full max-w-md">
      {steps.map((step, idx) => {
        const isLast = idx === steps.length - 1;
        const isActive = step.status === "active";
        const isCompleted = step.status === "completed";
        const isPending = step.status === "pending";
        const isRevealed = revealedSteps.has(step.id);
        const isFlashActive = step.id === "flash" && isActive;

        return (
          <div key={step.id} ref={isActive ? activeRef : undefined}>
            {/* Row: circle + header */}
            {!isFlashActive && (
              <div className="flex items-center gap-3">
                {/* Circle indicator — 48px */}
                <div className="relative flex flex-col items-center shrink-0" style={{ width: 48 }}>
                  <div
                    className={`w-12 h-12 rounded-full flex items-center justify-center ${
                      isCompleted
                        ? "bg-yumi-accent text-white"
                        : isActive
                          ? "bg-yumi-primary text-white animate-glow-pulse"
                          : "bg-yumi-elevated text-yumi-muted border border-yumi-border"
                    }`}
                    style={{
                      boxShadow: isActive
                        ? "0 0 24px rgba(255, 107, 53, 0.4), 0 0 48px rgba(255, 107, 53, 0.15)"
                        : isCompleted
                          ? "0 0 16px rgba(16, 185, 129, 0.3)"
                          : "none",
                      opacity: isPending ? 0.5 : 1,
                      transition: prefersReduced ? "none" : "all 300ms ease-out",
                    }}
                  >
                    {isCompleted ? (
                      <svg
                        className="w-5 h-5 timeline-check-icon"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2.5"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        aria-hidden="true"
                      >
                        <polyline points="20 6 9 17 4 12" />
                      </svg>
                    ) : (
                      STEP_ICONS[step.id]
                    )}
                  </div>
                </div>

                {/* Title + summary + edit */}
                <div className="flex-1 min-w-0 flex items-center gap-2">
                  <h3
                    className={`text-sm font-semibold ${
                      isPending ? "text-yumi-muted" : isActive ? "text-white" : "text-yumi-text"
                    }`}
                    style={{ opacity: isPending ? 0.5 : 1 }}
                  >
                    {t(step.titleKey)}
                  </h3>
                  {isCompleted && step.summary && (
                    <span className="text-xs text-yumi-muted truncate">
                      — {step.summary}
                    </span>
                  )}
                  <div className="flex-1" />
                  {isCompleted && (
                    <button
                      onClick={() => onEdit(step.id)}
                      className="group p-2 rounded-button text-yumi-muted hover:text-white hover:bg-yumi-elevated
                                 transition-all duration-200
                                 focus:outline-none focus:ring-2 focus:ring-yumi-primary/50"
                      style={{
                        transition: prefersReduced ? "color 0s, background-color 0s" : undefined,
                      }}
                      aria-label={t("timeline.edit")}
                    >
                      <svg
                        className="w-4 h-4 transition-transform duration-200 group-hover:scale-110 group-hover:rotate-12"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        aria-hidden="true"
                        style={{ transition: prefersReduced ? "none" : undefined }}
                      >
                        <path d="M11 4H4a2 2 0 00-2 2v14a2 2 0 002 2h14a2 2 0 002-2v-7" />
                        <path d="M18.5 2.5a2.121 2.121 0 013 3L12 15l-4 1 1-4 9.5-9.5z" />
                      </svg>
                    </button>
                  )}
                </div>
              </div>
            )}

            {/* Connector + content row */}
            {(!isLast || isActive) && (
              <div className="flex">
                {/* Connector column — hidden for active flash step */}
                {!isFlashActive && (
                  <div className="flex justify-center shrink-0" style={{ width: 48 }}>
                    {!isLast && (
                      <div
                        className="w-0.5"
                        style={{
                          minHeight: isActive ? undefined : 24,
                          alignSelf: "stretch",
                          background: isCompleted
                            ? "#10B981"
                            : isActive
                              ? "linear-gradient(to bottom, #FF6B35, #2A2A3A)"
                              : "#2A2A3A",
                          opacity: isPending ? 0.5 : 1,
                          transition: prefersReduced ? "none" : "background 300ms ease-out",
                        }}
                      />
                    )}
                  </div>
                )}

                {/* Content area — only for active step */}
                <div className={`flex-1 min-w-0 ${isFlashActive ? "" : "ml-3"}`}>
                  {isActive && (
                    <div
                      className={`glass rounded-card p-4 my-2 ${
                        isFlashActive
                          ? "glow-green border border-yumi-accent/50"
                          : "glow-orange border border-yumi-primary/20"
                      }`}
                      style={{
                        opacity: isRevealed ? 1 : 0,
                        transform: isRevealed ? "translateY(0)" : "translateY(-8px)",
                        transition: prefersReduced
                          ? "none"
                          : "opacity 250ms ease-out, transform 300ms cubic-bezier(0.34, 1.56, 0.64, 1)",
                      }}
                    >
                      {step.content}
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
