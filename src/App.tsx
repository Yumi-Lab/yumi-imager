import { useState, useEffect, useCallback, useRef } from "react";
import { useI18n } from "./i18n/useI18n";
import { tauriInvoke, tauriListen } from "./hooks/useTauri";
import { Timeline, type StepId, type TimelineStep } from "./components/Timeline";
import { BoardSelector } from "./components/BoardSelector";
import { ImageSelector } from "./components/ImageSelector";
import { DiskSelector } from "./components/DiskSelector";
import { FlashProgress } from "./components/FlashProgress";
import { ErrorBanner, mapErrorToKey } from "./components/ErrorBanner";
import type { Board, OsImage, DiskInfo, Catalog, FlashState } from "./types/flash";

type WizardStep = "board" | "os" | "sd" | "flash";

interface FlashResult {
  flash_id: string;
  success: boolean;
  message: string | null;
}

interface DownloadProgressPayload {
  bytes_done: number;
  bytes_total: number;
  speed_bps: number;
  eta_secs: number | null;
}

const LOCALE_LABELS: Record<string, string> = {
  en: "EN",
  fr: "FR",
};

const BUILD_VERSION = "0.1.0-dev.7";

function App() {
  const { t, locale, setLocale, availableLocales } = useI18n();

  // Wizard state
  const [currentStep, setCurrentStep] = useState<WizardStep>("board");
  const [selectedBoard, setSelectedBoard] = useState<Board | null>(null);
  const [selectedImage, setSelectedImage] = useState<OsImage | null>(null);
  const [selectedDisk, setSelectedDisk] = useState<DiskInfo | null>(null);

  // Data state
  const [boards, setBoards] = useState<Board[]>([]);
  const [images, setImages] = useState<OsImage[]>([]);
  const [disks, setDisks] = useState<DiskInfo[]>([]);

  // Loading states
  const [loadingCatalog, setLoadingCatalog] = useState(true);
  const [loadingImages, setLoadingImages] = useState(false);
  const [loadingDisks, setLoadingDisks] = useState(false);

  // Flash state
  const [flashState, setFlashState] = useState<FlashState | null>(null);
  const [flashBytes, setFlashBytes] = useState(0);
  const [flashTotal, setFlashTotal] = useState(0);
  const [flashSpeed, setFlashSpeed] = useState(0);
  const [flashEta, setFlashEta] = useState<number | null>(null);


  // Error state
  const [errorKey, setErrorKey] = useState<string | null>(null);

  // Debug log
  const [logs, setLogs] = useState<string[]>([]);
  const [showLogs, setShowLogs] = useState(false);
  const log = useCallback((msg: string) => {
    const ts = new Date().toISOString().slice(11, 23);
    setLogs((prev) => [...prev, `[${ts}] ${msg}`]);
  }, []);

  // Cancel ref to track if user cancelled
  const cancelledRef = useRef(false);

  // Load catalog on mount
  useEffect(() => {
    log(`Yumi Imager ${BUILD_VERSION}`);
    log("Loading catalog...");
    setLoadingCatalog(true);
    tauriInvoke<Catalog>("get_catalog")
      .then((catalog) => {
        log(`Catalog loaded: ${catalog.boards.length} boards`);
        setBoards(catalog.boards);
      })
      .catch((e) => {
        log(`Catalog error: ${e}`);
        setBoards([]);
      })
      .finally(() => setLoadingCatalog(false));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Listen for download progress events
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    tauriListen<DownloadProgressPayload>("download-progress", (payload) => {
      setFlashBytes(payload.bytes_done);
      setFlashTotal(payload.bytes_total);
      setFlashSpeed(payload.speed_bps);
      setFlashEta(payload.eta_secs);
    }).then((fn) => { unlisten = fn; });
    return () => { unlisten?.(); };
  }, []);

  // Board selection
  const handleBoardSelect = useCallback(
    (board: Board) => {
      log(`Board selected: ${board.name} (${board.id})`);
      setSelectedBoard(board);
      setSelectedImage(null);
      setSelectedDisk(null);
      setFlashState(null);
      setErrorKey(null);
      setCurrentStep("os");

      setLoadingImages(true);
      tauriInvoke<OsImage[]>("get_os_for_board", { boardId: board.id })
        .then((os) => {
          log(`OS images loaded: ${os.length} images`);
          setImages(os);
        })
        .catch((e) => {
          log(`OS images error: ${e}`);
          setImages([]);
        })
        .finally(() => setLoadingImages(false));
    },
    [log],
  );

  // Load disks
  const loadDisks = useCallback(() => {
    setLoadingDisks(true);
    tauriInvoke<DiskInfo[]>("list_disks")
      .then((d) => setDisks(d))
      .catch(() => setDisks([]))
      .finally(() => setLoadingDisks(false));
  }, []);

  // Image selection
  const handleImageSelect = useCallback((image: OsImage) => {
    log(`Image selected: ${image.name} (url=${image.url})`);
    setSelectedImage(image);
    setSelectedDisk(null);
    setFlashState(null);
    setErrorKey(null);
    setCurrentStep("sd");
    loadDisks();
  }, [loadDisks, log]);

  // Custom file via browse
  const handleCustomFile = useCallback((path: string) => {
    log(`Custom file selected: ${path}`);
    tauriInvoke<OsImage>("image_from_path", { path })
      .then((image) => {
        setSelectedBoard(null);
        setSelectedImage(image);
        setSelectedDisk(null);
        setFlashState(null);
        setErrorKey(null);
        setCurrentStep("sd");
        loadDisks();
      })
      .catch((err) => {
        setErrorKey(mapErrorToKey(String(err)));
      });
  }, [loadDisks]);

  // Disk selection -> start flash directly
  const handleDiskSelect = useCallback((disk: DiskInfo) => {
    log(`Disk selected: ${disk.short_name} (${disk.device_path}, ${disk.size_bytes} bytes, model=${disk.model})`);
    setSelectedDisk(disk);
    setFlashState(null);
    setErrorKey(null);
    startFlash(disk);
  }, [selectedImage]); // eslint-disable-line react-hooks/exhaustive-deps

  // Full flash pipeline: download -> extract -> write -> verify
  const startFlash = useCallback(async (disk: DiskInfo) => {
    if (!selectedImage) return;

    log(`=== FLASH START ===`);
    log(`Image: name=${selectedImage.name}, id=${selectedImage.id}, url=${selectedImage.url}, sha256=${selectedImage.sha256}, format=${(selectedImage as unknown as Record<string,string>).format}`);
    log(`Disk: ${disk.device_path}`);
    setCurrentStep("flash");
    cancelledRef.current = false;
    setErrorKey(null);

    try {
      // Check Full Disk Access on macOS
      log("Checking Full Disk Access...");
      const hasFDA = await tauriInvoke<boolean>("check_full_disk_access");
      log(`FDA: ${hasFDA}`);
      if (!hasFDA) {
        log("ERROR: No Full Disk Access");
        setFlashState("failed");
        setErrorKey("error.fda_required");
        await tauriInvoke("open_fda_settings");
        return;
      }

      log("Re-detecting disks...");
      const freshDisks = await tauriInvoke<DiskInfo[]>("list_disks");
      log(`Disks found: ${freshDisks.map(d => d.device_path).join(", ")}`);
      const stillPresent = freshDisks.some((d) => d.device_path === disk.device_path);
      if (!stillPresent) {
        log("ERROR: disk no longer present");
        setFlashState("failed");
        setErrorKey("error.disk_not_found");
        return;
      }

      let imagePath: string;

      const isLocalFile = !selectedImage.url || !selectedImage.url.startsWith("http");
      log(`isLocalFile=${isLocalFile}`);
      if (isLocalFile) {
        imagePath = selectedImage.url || selectedImage.id;
        log(`Using local file: ${imagePath}`);
      } else {
        setFlashState("downloading");
        setFlashBytes(0);
        setFlashTotal(0);
        setFlashSpeed(0);
        setFlashEta(null);
        log(`Downloading: ${selectedImage.url}`);

        imagePath = await tauriInvoke<string>("download_image", {
          url: selectedImage.url,
          sha256: selectedImage.sha256 || null,
        });
        log(`Downloaded to: ${imagePath}`);

        if (cancelledRef.current) { log("Cancelled after download"); setFlashState("cancelled"); return; }

        if (!imagePath.endsWith(".img")) {
          setFlashState("extracting");
          setFlashBytes(0);
          setFlashTotal(0);
          log(`Extracting: ${imagePath}`);

          imagePath = await tauriInvoke<string>("extract_image", {
            archivePath: imagePath,
          });
          log(`Extracted to: ${imagePath}`);

          if (cancelledRef.current) { log("Cancelled after extract"); setFlashState("cancelled"); return; }
        }
      }

      setFlashState("writing");
      setFlashBytes(0);
      setFlashTotal(0);
      setFlashSpeed(0);
      setFlashEta(null);
      log(`Writing: image=${imagePath} -> device=${disk.device_path}`);

      const result = await tauriInvoke<FlashResult>("start_flash", {
        request: {
          image_path: imagePath,
          device_path: disk.device_path,
        },
      });
      log(`Flash result: success=${result.success}, message=${result.message}`);

      if (cancelledRef.current) { setFlashState("cancelled"); return; }

      if (result.success) {
        log("=== FLASH COMPLETED ===");
        setFlashState("completed");
      } else {
        log(`=== FLASH FAILED: ${result.message} ===`);
        setFlashState("failed");
        setErrorKey(mapErrorToKey(result.message ?? "write_failed"));
      }
    } catch (err) {
      log(`=== FLASH EXCEPTION: ${err} ===`);
      if (cancelledRef.current) {
        setFlashState("cancelled");
      } else {
        setFlashState("failed");
        setErrorKey(mapErrorToKey(String(err)));
      }
    }
  }, [selectedImage, log]);

  // Cancel flash
  const handleCancelFlash = useCallback(() => {
    cancelledRef.current = true;
    setFlashState("cancelled");
  }, []);


  // Dismiss error
  const handleDismissError = useCallback(() => {
    setErrorKey(null);
  }, []);

  // Edit step (re-open)
  const handleEdit = useCallback((stepId: StepId) => {
    setCurrentStep(stepId);
    setErrorKey(null);
    if (stepId === "board") {
      setSelectedBoard(null);
      setSelectedImage(null);
      setSelectedDisk(null);
      setFlashState(null);
    } else if (stepId === "os") {
      setSelectedImage(null);
      setSelectedDisk(null);
      setFlashState(null);
    } else if (stepId === "sd") {
      setSelectedDisk(null);
      setFlashState(null);
      loadDisks();
    }
  }, [loadDisks]);

  // Periodic disk refresh when on SD step
  useEffect(() => {
    if (currentStep !== "sd") return;
    const interval = setInterval(loadDisks, 5000);
    return () => clearInterval(interval);
  }, [currentStep, loadDisks]);

  // Build step status
  const stepStatus = (step: WizardStep): "active" | "completed" | "pending" => {
    const order: WizardStep[] = ["board", "os", "sd", "flash"];
    const currentIdx = order.indexOf(currentStep);
    const stepIdx = order.indexOf(step);
    if (step === currentStep) return "active";
    if (stepIdx < currentIdx) return "completed";
    return "pending";
  };

  const isCustomOnly = selectedBoard?.id === "raspberry-pi" || selectedBoard?.id === "other";

  // Build timeline steps
  const timelineSteps: TimelineStep[] = [
    {
      id: "board",
      titleKey: "board.title",
      status: stepStatus("board"),
      summary: selectedBoard?.name,
      content: (
        <BoardSelector
          boards={boards}
          loading={loadingCatalog}
          onSelect={handleBoardSelect}
        />
      ),
    },
    {
      id: "os",
      titleKey: "os.title",
      status: stepStatus("os"),
      summary: selectedImage?.name,
      content: (
        <ImageSelector
          images={images}
          loading={loadingImages}
          customOnly={isCustomOnly ?? false}
          onSelect={handleImageSelect}
          onCustomFile={handleCustomFile}
        />
      ),
    },
    {
      id: "sd",
      titleKey: "sd.title",
      status: stepStatus("sd"),
      summary: selectedDisk ? `${selectedDisk.short_name}` : undefined,
      content: (
        <DiskSelector
          disks={disks}
          loading={loadingDisks}
          onSelect={handleDiskSelect}
          onRefresh={loadDisks}
        />
      ),
    },
    {
      id: "flash",
      titleKey: "flash.title",
      status: stepStatus("flash"),
      summary: flashState === "completed" ? t("flash.completed") : undefined,
      content: (
        <FlashProgress
          state={flashState}
          bytesDown={flashBytes}
          bytesTotal={flashTotal}
          speedBps={flashSpeed}
          etaSecs={flashEta}
          onCancel={handleCancelFlash}
        />
      ),
    },
  ];

  return (
    <div className="relative min-h-screen overflow-hidden">
      {/* Gradient mesh background */}
      <div
        className="fixed inset-0 pointer-events-none"
        style={{
          background: `
            radial-gradient(ellipse 80% 60% at 20% 10%, rgba(255, 107, 53, 0.06) 0%, transparent 60%),
            radial-gradient(ellipse 60% 80% at 80% 90%, rgba(16, 185, 129, 0.04) 0%, transparent 60%),
            radial-gradient(ellipse 70% 50% at 50% 50%, rgba(42, 42, 58, 0.3) 0%, transparent 70%),
            var(--yumi-bg)
          `,
        }}
      />

      <div className="relative flex flex-col items-center min-h-screen text-yumi-text p-6 max-w-[480px] mx-auto">
        {/* Header + Language on same line */}
        <div className="w-full flex items-center justify-between mb-1">
          <h1 className="text-2xl font-bold tracking-widest uppercase text-yumi-text">
            {t("app.title")}
          </h1>
          <div role="radiogroup" aria-label={t("app.language")}>
            <div className="flex glass rounded-full p-0.5 gap-0.5">
              {availableLocales.map((loc) => (
                <button
                  key={loc}
                  role="radio"
                  aria-checked={locale === loc}
                  onClick={() => setLocale(loc)}
                  className={`px-3 py-1 text-xs font-semibold rounded-full transition-all duration-200
                             focus:outline-none focus:ring-2 focus:ring-yumi-primary/40
                             ${locale === loc
                               ? "bg-yumi-primary text-white shadow-glow"
                               : "text-yumi-muted hover:text-yumi-text"}`}
                >
                  {LOCALE_LABELS[loc] ?? loc.toUpperCase()}
                </button>
              ))}
            </div>
          </div>
        </div>
        <p className="text-yumi-muted text-sm mb-6 tracking-wide self-start">{t("app.subtitle")}</p>

        {/* Error banner */}
        {errorKey && (
          <div className="mb-4 w-full">
            <ErrorBanner errorKey={errorKey} onDismiss={handleDismissError} />
          </div>
        )}

        {/* Timeline */}
        <Timeline steps={timelineSteps} onEdit={handleEdit} />

        {/* Debug log toggle */}
        <button
          onClick={() => setShowLogs((v) => !v)}
          className="mt-6 text-[10px] text-yumi-muted/40 hover:text-yumi-muted transition-colors"
        >
          {showLogs ? "Hide logs" : "Show logs"}
        </button>

        {/* Debug log panel */}
        {showLogs && (
          <div className="w-full mt-2 mb-4">
            <pre
              className="w-full max-h-60 overflow-auto p-3 rounded-card bg-black/50 text-[10px] font-mono text-green-400 whitespace-pre-wrap break-all select-all"
            >
              {logs.join("\n") || "No logs yet"}
            </pre>
            <button
              onClick={() => { navigator.clipboard.writeText(logs.join("\n")); }}
              className="mt-1 text-[10px] text-yumi-muted hover:text-yumi-text transition-colors"
            >
              Copy to clipboard
            </button>
          </div>
        )}

      </div>
    </div>
  );
}

export default App;
