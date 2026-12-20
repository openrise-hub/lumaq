import { Button } from "@ui-sdk/react/button";
import { CheckIcon, CircleDotIcon, CropIcon, XIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import type { AreaRegion } from "../types/lumaq";

export type AspectPreset = "free" | "16:9" | "9:16" | "1:1";

export function clampRegionToMonitor(
  region: AreaRegion,
  monitorWidth: number,
  monitorHeight: number,
): AreaRegion {
  const maxW = Math.max(2, Math.floor(monitorWidth));
  const maxH = Math.max(2, Math.floor(monitorHeight));
  const width = Math.max(2, Math.min(maxW, Math.round(region.width)));
  const height = Math.max(2, Math.min(maxH, Math.round(region.height)));
  const x = Math.max(0, Math.min(maxW - width, Math.round(region.x)));
  const y = Math.max(0, Math.min(maxH - height, Math.round(region.y)));
  return { x, y, width, height };
}

export function computeAspectRegion(
  monitorWidth: number,
  monitorHeight: number,
  preset: Exclude<AspectPreset, "free">,
): AreaRegion {
  const ratio = preset === "16:9" ? 16 / 9 : preset === "9:16" ? 9 / 16 : 1;
  let width = Math.round(monitorWidth * 0.65);
  let height = Math.round(width / ratio);
  if (height > monitorHeight * 0.8) {
    height = Math.round(monitorHeight * 0.8);
    width = Math.round(height * ratio);
  }
  width = Math.max(2, width - (width % 2));
  height = Math.max(2, height - (height % 2));
  const x = Math.max(0, Math.round((monitorWidth - width) / 2));
  const y = Math.max(0, Math.round((monitorHeight - height) / 2));
  return clampRegionToMonitor(
    { x, y, width, height },
    monitorWidth,
    monitorHeight,
  );
}

interface AreaSelectorOverlayProps {
  monitorWidth: number;
  monitorHeight: number;
  initialRegion: AreaRegion;
  backdropUrl?: string | null;
  onConfirm: (region: AreaRegion, startImmediately: boolean) => void;
  onCancel: () => void;
}

type DragMode =
  | { kind: "draw"; startX: number; startY: number }
  | { kind: "move"; startX: number; startY: number; origin: AreaRegion }
  | {
      kind: "resize";
      corner: "nw" | "ne" | "sw" | "se";
      startX: number;
      startY: number;
      origin: AreaRegion;
    };

export function AreaSelectorOverlay({
  monitorWidth,
  monitorHeight,
  initialRegion,
  backdropUrl,
  onConfirm,
  onCancel,
}: AreaSelectorOverlayProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [region, setRegion] = useState<AreaRegion>(() =>
    clampRegionToMonitor(initialRegion, monitorWidth, monitorHeight),
  );
  const [aspect, setAspect] = useState<AspectPreset>("free");
  const [dragMode, setDragMode] = useState<DragMode | null>(null);

  const toMonitorCoords = useCallback(
    (clientX: number, clientY: number) => {
      const rect = containerRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) {
        return { x: 0, y: 0 };
      }
      const normX = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      const normY = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
      return {
        x: Math.round(normX * monitorWidth),
        y: Math.round(normY * monitorHeight),
      };
    },
    [monitorHeight, monitorWidth],
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onCancel();
      } else if (event.key === "Enter") {
        event.preventDefault();
        onConfirm(region, false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onCancel, onConfirm, region]);

  const applyAspectConstraint = useCallback(
    (nextWidth: number, nextHeight: number): { width: number; height: number } => {
      if (aspect === "free") {
        return { width: nextWidth, height: nextHeight };
      }
      const ratio = aspect === "16:9" ? 16 / 9 : aspect === "9:16" ? 9 / 16 : 1;
      const adjustedHeight = Math.max(2, Math.round(nextWidth / ratio));
      return { width: nextWidth, height: adjustedHeight };
    },
    [aspect],
  );

  const handleCanvasPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    if ((event.target as HTMLElement).closest("[data-overlay-hud]")) {
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    const point = toMonitorCoords(event.clientX, event.clientY);
    setDragMode({ kind: "draw", startX: point.x, startY: point.y });
    setRegion(
      clampRegionToMonitor(
        { x: point.x, y: point.y, width: 2, height: 2 },
        monitorWidth,
        monitorHeight,
      ),
    );
  };

  const handleBoxPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    event.stopPropagation();
    containerRef.current?.setPointerCapture(event.pointerId);
    const point = toMonitorCoords(event.clientX, event.clientY);
    setDragMode({
      kind: "move",
      startX: point.x,
      startY: point.y,
      origin: region,
    });
  };

  const startCornerResize = (
    corner: "nw" | "ne" | "sw" | "se",
    event: React.PointerEvent<HTMLDivElement>,
  ) => {
    event.stopPropagation();
    containerRef.current?.setPointerCapture(event.pointerId);
    const point = toMonitorCoords(event.clientX, event.clientY);
    setDragMode({
      kind: "resize",
      corner,
      startX: point.x,
      startY: point.y,
      origin: region,
    });
  };

  const handlePointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragMode) {
      return;
    }
    const point = toMonitorCoords(event.clientX, event.clientY);
    if (dragMode.kind === "draw") {
      const rawW = Math.max(2, Math.abs(point.x - dragMode.startX));
      const rawH = Math.max(2, Math.abs(point.y - dragMode.startY));
      const sized = applyAspectConstraint(rawW, rawH);
      const x =
        point.x >= dragMode.startX
          ? dragMode.startX
          : dragMode.startX - sized.width;
      const y =
        point.y >= dragMode.startY
          ? dragMode.startY
          : dragMode.startY - sized.height;
      setRegion(
        clampRegionToMonitor(
          { x, y, width: sized.width, height: sized.height },
          monitorWidth,
          monitorHeight,
        ),
      );
      return;
    }

    const dx = point.x - dragMode.startX;
    const dy = point.y - dragMode.startY;
    if (dragMode.kind === "move") {
      setRegion(
        clampRegionToMonitor(
          {
            ...dragMode.origin,
            x: dragMode.origin.x + dx,
            y: dragMode.origin.y + dy,
          },
          monitorWidth,
          monitorHeight,
        ),
      );
      return;
    }

    const orig = dragMode.origin;
    let x = orig.x;
    let y = orig.y;
    let width: number;
    let height: number;

    if (dragMode.corner === "se") {
      width = Math.max(20, orig.width + dx);
      height = Math.max(20, orig.height + dy);
    } else if (dragMode.corner === "sw") {
      width = Math.max(20, orig.width - dx);
      x = orig.x + (orig.width - width);
      height = Math.max(20, orig.height + dy);
    } else if (dragMode.corner === "ne") {
      width = Math.max(20, orig.width + dx);
      height = Math.max(20, orig.height - dy);
      y = orig.y + (orig.height - height);
    } else {
      width = Math.max(20, orig.width - dx);
      height = Math.max(20, orig.height - dy);
      x = orig.x + (orig.width - width);
      y = orig.y + (orig.height - height);
    }

    const sized = applyAspectConstraint(width, height);
    setRegion(
      clampRegionToMonitor(
        { x, y, width: sized.width, height: sized.height },
        monitorWidth,
        monitorHeight,
      ),
    );
  };

  const handlePointerUp = () => {
    setDragMode(null);
  };

  const leftPct = (region.x / monitorWidth) * 100;
  const topPct = (region.y / monitorHeight) * 100;
  const widthPct = (region.width / monitorWidth) * 100;
  const heightPct = (region.height / monitorHeight) * 100;

  return (
    <div
      ref={containerRef}
      role="dialog"
      aria-label="Screen area selector"
      onPointerDown={handleCanvasPointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      className="fixed inset-0 z-50 cursor-crosshair select-none overflow-hidden bg-black/40"
    >
      {backdropUrl && (
        <img
          src={backdropUrl}
          alt=""
          draggable={false}
          className="absolute inset-0 w-full h-full object-fill pointer-events-none select-none"
        />
      )}

      <div
        onPointerDown={handleBoxPointerDown}
        style={{
          left: `${leftPct}%`,
          top: `${topPct}%`,
          width: `${widthPct}%`,
          height: `${heightPct}%`,
          boxShadow: "0 0 0 9999px rgba(8, 10, 14, 0.54)",
        }}
        className="absolute border-2 border-[var(--accent-record)] cursor-move"
      >
        {dragMode && (
          <div className="absolute inset-0 grid grid-cols-3 grid-rows-3 pointer-events-none">
            {Array.from({ length: 9 }).map((_, idx) => (
              <div key={idx} className="border border-white/15" />
            ))}
          </div>
        )}

        <div className="absolute -top-8 left-0 px-2.5 py-1 rounded bg-[#0c0d10]/92 border border-white/15 text-[11px] font-medium text-white tabular-nums whitespace-nowrap pointer-events-none">
          {region.width} x {region.height}
        </div>

        <div
          onPointerDown={(event) => startCornerResize("nw", event)}
          className="absolute -top-1.5 -left-1.5 w-3.5 h-3.5 rounded-xs bg-white border-2 border-[var(--accent-record)] cursor-nwse-resize"
        />
        <div
          onPointerDown={(event) => startCornerResize("ne", event)}
          className="absolute -top-1.5 -right-1.5 w-3.5 h-3.5 rounded-xs bg-white border-2 border-[var(--accent-record)] cursor-nesw-resize"
        />
        <div
          onPointerDown={(event) => startCornerResize("sw", event)}
          className="absolute -bottom-1.5 -left-1.5 w-3.5 h-3.5 rounded-xs bg-white border-2 border-[var(--accent-record)] cursor-nesw-resize"
        />
        <div
          onPointerDown={(event) => startCornerResize("se", event)}
          className="absolute -bottom-1.5 -right-1.5 w-3.5 h-3.5 rounded-xs bg-white border-2 border-[var(--accent-record)] cursor-nwse-resize"
        />
      </div>

      <div
        data-overlay-hud="true"
        className="fixed bottom-6 left-1/2 -translate-x-1/2 z-50 studio-card px-3.5 py-2 shadow-2xl flex flex-wrap items-center gap-2 cursor-default"
      >
        <div className="flex items-center gap-1.5 text-xs font-medium pr-1">
          <CropIcon
            className="w-3.5 h-3.5 text-[var(--accent-record)]"
            aria-hidden="true"
          />
          <span>Drag on screen</span>
        </div>

        <div className="flex items-center gap-1">
          {(["free", "16:9", "9:16", "1:1"] as const).map((preset) => (
            <Button
              key={preset}
              onClick={() => {
                setAspect(preset);
                if (preset !== "free") {
                  setRegion(
                    computeAspectRegion(monitorWidth, monitorHeight, preset),
                  );
                }
              }}
              className={`!h-7 !px-2 text-xs ${
                aspect === preset
                  ? "!bg-[var(--ui-primary)] !text-[var(--ui-primary-foreground)] !border-[var(--ui-primary)]"
                  : ""
              }`}
            >
              {preset === "free" ? "Free" : preset}
            </Button>
          ))}
        </div>

        <div className="flex items-center gap-1.5 pl-1">
          <Button
            onClick={() => onConfirm(region, true)}
            className="record-cta !h-7 !px-3 text-xs inline-flex items-center gap-1.5"
          >
            <CircleDotIcon className="w-3.5 h-3.5" aria-hidden="true" />
            Record Area
          </Button>
          <Button
            onClick={() => onConfirm(region, false)}
            className="!h-7 !px-2.5 text-xs inline-flex items-center gap-1"
          >
            <CheckIcon className="w-3.5 h-3.5" aria-hidden="true" />
            Use Area
          </Button>
          <Button
            onClick={onCancel}
            className="!h-7 !px-2 text-xs inline-flex items-center gap-1"
          >
            <XIcon className="w-3.5 h-3.5" aria-hidden="true" />
            Cancel
          </Button>
        </div>
      </div>
    </div>
  );
}
