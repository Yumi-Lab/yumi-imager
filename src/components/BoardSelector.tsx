import { useMemo, useState } from "react";
import { useI18n } from "../i18n/useI18n";
import type { Board } from "../types/flash";

interface BoardSelectorProps {
  boards: Board[];
  loading: boolean;
  onSelect: (board: Board) => void;
}

export function BoardSelector({ boards, loading, onSelect }: BoardSelectorProps) {
  const { t } = useI18n();
  const [selectedBrand, setSelectedBrand] = useState("");
  const [selectedBoardId, setSelectedBoardId] = useState("");

  const brands = useMemo(() => {
    const seen = new Set<string>();
    return boards
      .map((b) => b.brand)
      .filter((brand) => {
        if (seen.has(brand)) return false;
        seen.add(brand);
        return true;
      });
  }, [boards]);

  const filteredBoards = useMemo(
    () => (selectedBrand ? boards.filter((b) => b.brand === selectedBrand) : []),
    [boards, selectedBrand],
  );

  const handleBrandChange = (brand: string) => {
    setSelectedBrand(brand);
    setSelectedBoardId("");

    // If only one board for this brand, auto-select it
    const matching = boards.filter((b) => b.brand === brand);
    if (matching.length === 1) {
      setSelectedBoardId(matching[0].id);
      onSelect(matching[0]);
    }
  };

  const handleBoardChange = (boardId: string) => {
    setSelectedBoardId(boardId);
    const board = boards.find((b) => b.id === boardId);
    if (board) onSelect(board);
  };

  if (loading) {
    return (
      <div className="w-full flex flex-col gap-3 animate-fade-in">
        <div className="h-12 rounded-xl bg-yumi-elevated shimmer-bg" />
        <div className="h-12 rounded-xl bg-yumi-elevated shimmer-bg" />
      </div>
    );
  }

  if (boards.length === 0) {
    return (
      <div className="w-full flex flex-col items-center justify-center py-8 animate-fade-in">
        <svg className="w-12 h-12 text-yumi-muted mb-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
          <rect x="2" y="3" width="20" height="14" rx="2" />
          <path d="M8 21h8" />
          <path d="M12 17v4" />
        </svg>
        <span className="text-sm text-yumi-muted">{t("board.empty")}</span>
      </div>
    );
  }

  return (
    <div className="w-full flex flex-col gap-3 animate-fade-in">
      {/* Brand select */}
      <div className="relative">
        <select
          value={selectedBrand}
          onChange={(e) => handleBrandChange(e.target.value)}
          className="w-full h-12 px-4 pr-10 rounded-xl glass text-sm font-medium text-yumi-text
                     appearance-none cursor-pointer
                     focus:outline-none focus:ring-2 focus:ring-yumi-primary/60 focus:ring-offset-2 focus:ring-offset-yumi-bg
                     transition-all duration-200"
        >
          <option value="" disabled>
            {t("board.select_brand")}
          </option>
          {brands.map((brand) => (
            <option key={brand} value={brand}>
              {brand}
            </option>
          ))}
        </select>
        <svg
          className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 w-5 h-5 text-yumi-muted"
          viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"
        >
          <polyline points="6 9 12 15 18 9" />
        </svg>
      </div>

      {/* Board select — shown only when brand is selected and more than 1 board */}
      {selectedBrand && filteredBoards.length > 1 && (
        <div className="relative animate-fade-in">
          <select
            value={selectedBoardId}
            onChange={(e) => handleBoardChange(e.target.value)}
            className="w-full h-12 px-4 pr-10 rounded-xl glass text-sm font-medium text-yumi-text
                       appearance-none cursor-pointer
                       focus:outline-none focus:ring-2 focus:ring-yumi-primary/60 focus:ring-offset-2 focus:ring-offset-yumi-bg
                       transition-all duration-200"
          >
            <option value="" disabled>
              {t("board.select_board")}
            </option>
            {filteredBoards.map((board) => (
              <option key={board.id} value={board.id}>
                {board.name}
              </option>
            ))}
          </select>
          <svg
            className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 w-5 h-5 text-yumi-muted"
            viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"
          >
            <polyline points="6 9 12 15 18 9" />
          </svg>
        </div>
      )}
    </div>
  );
}
