import { useCallback, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { useI18n } from "../i18n/useI18n";
import { Loader } from "./Loader";
import type { OsImage } from "../types/flash";

interface ImageSelectorProps {
  images: OsImage[];
  loading: boolean;
  customOnly: boolean;
  onSelect: (image: OsImage) => void;
  onCustomFile: (path: string) => void;
}

function ImageCard({
  image,
  onSelect,
}: {
  image: OsImage;
  onSelect: (image: OsImage) => void;
}) {
  const [pressed, setPressed] = useState(false);

  const handleClick = useCallback(() => {
    setPressed(true);
    setTimeout(() => {
      setPressed(false);
      onSelect(image);
    }, 150);
  }, [image, onSelect]);

  return (
    <button
      onClick={handleClick}
      style={
        pressed
          ? { transform: "scale(0.97)", transition: "transform 0.1s ease-out" }
          : { transform: "scale(1)", transition: "transform 0.2s ease-out" }
      }
      className="group relative w-full flex items-center gap-3 p-4 rounded-card glass cursor-pointer
                 focus:outline-none focus:ring-2 focus:ring-yumi-primary/60 focus:ring-offset-2 focus:ring-offset-yumi-bg
                 animate-fade-in text-left"
      aria-label={`${image.name} ${image.version}`}
    >
      {/* Hover border glow */}
      <div className="pointer-events-none absolute inset-0 rounded-card border border-transparent group-hover:border-yumi-primary/40 transition-colors duration-300" />

      {/* Hover glow background */}
      <div className="pointer-events-none absolute inset-0 rounded-card opacity-0 group-hover:opacity-100 transition-opacity duration-300 bg-yumi-primary/[0.04]" />

      {/* OS icon */}
      <div className="relative flex-shrink-0 w-10 h-10 rounded-xl bg-yumi-elevated flex items-center justify-center">
        <svg
          className="w-5 h-5 text-yumi-primary"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <rect x="4" y="4" width="16" height="16" rx="2" />
          <path d="M9 9h6v6H9z" />
          <path d="M9 1v3M15 1v3M9 20v3M15 20v3M1 9h3M1 15h3M20 9h3M20 15h3" />
        </svg>
      </div>

      {/* Name + version */}
      <div className="relative flex-1 min-w-0">
        <span className="block text-sm font-semibold text-yumi-text group-hover:text-white transition-colors duration-200 truncate">
          {image.name}
        </span>
        <span className="block text-xs text-yumi-muted mt-0.5">{image.version}</span>
      </div>

      {/* Size badge pill */}
      <span className="relative flex-shrink-0 text-xs font-medium text-yumi-muted bg-yumi-elevated px-2.5 py-1 rounded-full">
        {image.size}
      </span>
    </button>
  );
}

function BrowseButton({
  onCustomFile,
}: {
  onCustomFile: (path: string) => void;
}) {
  const { t } = useI18n();

  const handleBrowse = useCallback(async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Images", extensions: ["img", "gz", "xz", "zip"] }],
    });
    if (selected) {
      onCustomFile(selected);
    }
  }, [onCustomFile]);

  return (
    <button
      onClick={handleBrowse}
      className="group relative w-full flex flex-col items-center justify-center p-6 rounded-card cursor-pointer
                 transition-all duration-300 overflow-hidden
                 focus:outline-none focus:ring-2 focus:ring-yumi-primary/60 focus:ring-offset-2 focus:ring-offset-yumi-bg"
      aria-label={t("os.drop_custom")}
    >
      <div className="pointer-events-none absolute inset-0 rounded-card border-2 border-dashed border-yumi-border group-hover:border-yumi-muted transition-colors duration-300" />

      <div className="relative mb-3 transition-transform duration-300 group-hover:-translate-y-0.5">
        <svg
          className="w-10 h-10 text-yumi-muted group-hover:text-yumi-text transition-colors duration-300"
          viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"
        >
          <path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4" />
          <polyline points="17 8 12 3 7 8" />
          <line x1="12" y1="3" x2="12" y2="15" />
        </svg>
      </div>

      <span className="relative text-sm text-yumi-muted group-hover:text-yumi-text transition-colors duration-300 text-center">
        {t("os.drop_custom")}
      </span>
    </button>
  );
}

export function ImageSelector({
  images,
  loading,
  customOnly,
  onSelect,
  onCustomFile,
}: ImageSelectorProps) {
  const { t } = useI18n();

  if (loading) {
    return <Loader mode="skeleton" text={t("loading.default")} />;
  }

  return (
    <div className="w-full space-y-3">
      {/* OS images list */}
      {!customOnly &&
        images.map((img) => (
          <ImageCard key={img.id} image={img} onSelect={onSelect} />
        ))}

      {/* Divider */}
      {!customOnly && images.length > 0 && (
        <div className="flex items-center gap-3 py-1">
          <div className="flex-1 h-px bg-yumi-border" />
          <span className="text-xs font-medium text-yumi-muted uppercase tracking-widest">
            {t("os.or_divider")}
          </span>
          <div className="flex-1 h-px bg-yumi-border" />
        </div>
      )}

      {/* Drop zone */}
      <BrowseButton onCustomFile={onCustomFile} />
    </div>
  );
}
