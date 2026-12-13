import { Button } from "@ui-sdk/react/button";
import { Field, FieldLabel } from "@ui-sdk/react/field";
import {
  NumberInput,
  NumberInputControl,
  NumberInputDecrement,
  NumberInputGroup,
  NumberInputIncrement,
} from "@ui-sdk/react/number-input";
import {
  SegmentedControl,
  SegmentedControlIndicator,
  SegmentedControlItem,
} from "@ui-sdk/react/segmented-control";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import {
  AppWindowIcon,
  CropIcon,
  CrosshairIcon,
  MinusIcon,
  MonitorIcon,
  PlusIcon,
  RefreshCwIcon,
} from "lucide-react";
import { useRef, useState } from "react";
import type {
  AreaRegion,
  CaptureMode,
  MonitorInfo,
  TargetSelection,
  WindowInfo,
} from "../types/lumaq";
import {
  clampRegionToMonitor,
  computeAspectRegion,
} from "./AreaSelectorOverlay";

interface SourcePanelProps {
  target: TargetSelection;
  monitors: MonitorInfo[];
  windows: WindowInfo[];
  disabled: boolean;
  onTargetChange: (next: TargetSelection) => void;
  onRefreshTargets: () => void;
  onOpenAreaSelector: () => void;
}

type PreviewDrag =
  | { kind: "draw"; startX: number; startY: number }
  | { kind: "move"; startX: number; startY: number; origin: AreaRegion };

export function SourcePanel({
  target,
  monitors,
  windows,
  disabled,
  onTargetChange,
  onRefreshTargets,
  onOpenAreaSelector,
}: SourcePanelProps) {
  const previewRef = useRef<HTMLDivElement | null>(null);
  const [previewDrag, setPreviewDrag] = useState<PreviewDrag | null>(null);

  const activeMonitor = monitors[target.monitorIndex] ?? monitors[0];
  const monitorWidth = activeMonitor?.width ?? 1920;
  const monitorHeight = activeMonitor?.height ?? 1080;
  const region: AreaRegion = target.region ?? {
    x: 120,
    y: 80,
    width: 1280,
    height: 720,
  };

  const updateRegion = (patch: Partial<AreaRegion>) => {
    const nextRegion = clampRegionToMonitor(
      {
        x: patch.x ?? region.x,
        y: patch.y ?? region.y,
        width: patch.width ?? region.width,
        height: patch.height ?? region.height,
      },
      monitorWidth,
      monitorHeight,
    );
    onTargetChange({
      ...target,
      region: nextRegion,
    });
  };

  const handleModeChange = (value: string | null) => {
    if (value !== "fullScreen" && value !== "window" && value !== "area") {
      return;
    }
    const mode: CaptureMode = value;
    const nextWindow =
      mode === "window" && !target.windowId ? windows[0] : undefined;
    onTargetChange({
      ...target,
      mode,
      windowId: nextWindow ? nextWindow.id : target.windowId,
      windowTitle: nextWindow ? nextWindow.title : target.windowTitle,
      region: mode === "area" ? region : target.region,
    });
  };

  const toPreviewCoords = (clientX: number, clientY: number) => {
    const rect = previewRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) {
      return { x: 0, y: 0 };
    }
    const normX = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const normY = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
    return {
      x: Math.round(normX * monitorWidth),
      y: Math.round(normY * monitorHeight),
    };
  };

  const handlePreviewPointerDown = (
    event: React.PointerEvent<HTMLDivElement>,
  ) => {
    if (disabled) {
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    const point = toPreviewCoords(event.clientX, event.clientY);
    setPreviewDrag({ kind: "draw", startX: point.x, startY: point.y });
    updateRegion({ x: point.x, y: point.y, width: 2, height: 2 });
  };

  const handleBoxPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
    if (disabled) {
      return;
    }
    event.stopPropagation();
    previewRef.current?.setPointerCapture(event.pointerId);
    const point = toPreviewCoords(event.clientX, event.clientY);
    setPreviewDrag({
      kind: "move",
      startX: point.x,
      startY: point.y,
      origin: region,
    });
  };

  const handlePreviewPointerMove = (
    event: React.PointerEvent<HTMLDivElement>,
  ) => {
    if (!previewDrag || disabled) {
      return;
    }
    const point = toPreviewCoords(event.clientX, event.clientY);
    if (previewDrag.kind === "draw") {
      const x = Math.min(previewDrag.startX, point.x);
      const y = Math.min(previewDrag.startY, point.y);
      const width = Math.max(2, Math.abs(point.x - previewDrag.startX));
      const height = Math.max(2, Math.abs(point.y - previewDrag.startY));
      updateRegion({ x, y, width, height });
      return;
    }
    const dx = point.x - previewDrag.startX;
    const dy = point.y - previewDrag.startY;
    updateRegion({
      x: previewDrag.origin.x + dx,
      y: previewDrag.origin.y + dy,
      width: previewDrag.origin.width,
      height: previewDrag.origin.height,
    });
  };

  const handlePreviewPointerUp = () => {
    setPreviewDrag(null);
  };

  const previewLeft = `${(region.x / monitorWidth) * 100}%`;
  const previewTop = `${(region.y / monitorHeight) * 100}%`;
  const previewWidth = `${Math.max(4, (region.width / monitorWidth) * 100)}%`;
  const previewHeight = `${Math.max(6, (region.height / monitorHeight) * 100)}%`;

  return (
    <section className="p-4 flex flex-col gap-3.5">
      <div className="flex items-center gap-2">
        <Field className="flex-1">
          <FieldLabel className="sr-only">Capture mode</FieldLabel>
          <SegmentedControl
            value={target.mode}
            onValueChange={handleModeChange}
            disabled={disabled}
          >
            <SegmentedControlIndicator />
            <SegmentedControlItem value="fullScreen">
              <MonitorIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Full Screen
            </SegmentedControlItem>
            <SegmentedControlItem value="window">
              <AppWindowIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Window
            </SegmentedControlItem>
            <SegmentedControlItem value="area">
              <CropIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Custom Area
            </SegmentedControlItem>
          </SegmentedControl>
        </Field>
        <Button
          disabled={disabled}
          onClick={onRefreshTargets}
          aria-label="Refresh capture sources"
          className="!h-9 !w-9 !p-0 shrink-0 inline-flex items-center justify-center"
        >
          <RefreshCwIcon className="w-3.5 h-3.5" aria-hidden="true" />
        </Button>
      </div>

      {target.mode !== "window" && monitors.length > 0 && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
          {monitors.map((monitor, index) => {
            const selected = target.monitorIndex === index;
            return (
              <Button
                key={`${monitor.id}-${monitor.name}`}
                disabled={disabled}
                onClick={() =>
                  onTargetChange({ ...target, monitorIndex: index })
                }
                className={`!h-auto px-3 py-2 rounded-lg text-left flex items-center justify-between gap-2 border ${
                  selected
                    ? "!border-[var(--ui-primary)] !bg-[var(--surface-elevated)]"
                    : "!border-[var(--surface-border)] !bg-transparent"
                }`}
              >
                <span className="text-xs font-medium truncate">
                  {monitor.name}
                </span>
                <span className="text-[11px] tabular-nums text-[var(--text-secondary)] shrink-0">
                  {monitor.width}x{monitor.height}
                </span>
              </Button>
            );
          })}
        </div>
      )}

      {target.mode === "window" && (
        <Field>
          <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
            Target window
          </FieldLabel>
          <Select
            disabled={disabled}
            placeholder="Select an open window"
            value={target.windowId}
            items={windows.map((win) => ({
              value: win.id,
              label: `${win.title} (${win.width}x${win.height})`,
            }))}
            onValueChange={(value) => {
              const found = windows.find((win) => win.id === value);
              onTargetChange({
                ...target,
                windowId: value,
                windowTitle: found?.title ?? null,
              });
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {windows.map((win) => (
                <SelectItem key={win.id} value={win.id}>
                  {win.title} ({win.width}x{win.height})
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      )}

      {target.mode === "area" && (
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              <Button
                disabled={disabled}
                onClick={onOpenAreaSelector}
                className="!h-7 !px-2.5 inline-flex items-center gap-1.5 text-xs !border-[var(--accent-record)] !text-[var(--text-primary)]"
              >
                <CrosshairIcon
                  className="w-3.5 h-3.5 text-[var(--accent-record)]"
                  aria-hidden="true"
                />
                Drag on Screen
              </Button>
              {(["16:9", "9:16", "1:1"] as const).map((preset) => (
                <Button
                  key={preset}
                  disabled={disabled}
                  onClick={() =>
                    onTargetChange({
                      ...target,
                      region: computeAspectRegion(
                        monitorWidth,
                        monitorHeight,
                        preset,
                      ),
                    })
                  }
                  className="!h-7 !px-2 text-xs tabular-nums"
                >
                  Preset {preset}
                </Button>
              ))}
            </div>
            <span className="text-[11px] tabular-nums text-[var(--text-secondary)]">
              {region.width} x {region.height} ({region.x}, {region.y})
            </span>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-12 gap-3 items-center">
            <div className="md:col-span-5">
              <div
                ref={previewRef}
                aria-label="Visual Bounds Preview"
                onPointerDown={handlePreviewPointerDown}
                onPointerMove={handlePreviewPointerMove}
                onPointerUp={handlePreviewPointerUp}
                className="relative w-full aspect-video rounded-md border border-[var(--surface-border)] bg-[var(--surface-canvas)] overflow-hidden cursor-crosshair select-none"
              >
                <div
                  onPointerDown={handleBoxPointerDown}
                  style={{
                    left: previewLeft,
                    top: previewTop,
                    width: previewWidth,
                    height: previewHeight,
                  }}
                  className="absolute border-2 border-[var(--accent-record)] bg-[var(--accent-record)]/15 rounded-xs cursor-move"
                />
              </div>
            </div>

            <div className="md:col-span-7 grid grid-cols-2 gap-2.5">
              <RegionNumberField
                label="Region X"
                value={region.x}
                min={0}
                max={Math.max(0, monitorWidth - 2)}
                disabled={disabled}
                onChange={(val) => updateRegion({ x: val })}
              />
              <RegionNumberField
                label="Region Y"
                value={region.y}
                min={0}
                max={Math.max(0, monitorHeight - 2)}
                disabled={disabled}
                onChange={(val) => updateRegion({ y: val })}
              />
              <RegionNumberField
                label="Region Width"
                value={region.width}
                min={2}
                max={monitorWidth}
                disabled={disabled}
                onChange={(val) => updateRegion({ width: val })}
              />
              <RegionNumberField
                label="Region Height"
                value={region.height}
                min={2}
                max={monitorHeight}
                disabled={disabled}
                onChange={(val) => updateRegion({ height: val })}
              />
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

interface RegionNumberFieldProps {
  label: string;
  value: number;
  min: number;
  max: number;
  disabled: boolean;
  onChange: (value: number) => void;
}

function RegionNumberField({
  label,
  value,
  min,
  max,
  disabled,
  onChange,
}: RegionNumberFieldProps) {
  return (
    <Field>
      <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
        {label}
      </FieldLabel>
      <NumberInput
        value={value}
        min={min}
        max={max}
        step={10}
        disabled={disabled}
        onValueChange={(next) => {
          if (typeof next === "number" && Number.isFinite(next)) {
            onChange(Math.round(next));
          }
        }}
      >
        <NumberInputGroup>
          <NumberInputDecrement aria-label={`Decrease ${label}`}>
            <MinusIcon className="w-3 h-3" aria-hidden="true" />
          </NumberInputDecrement>
          <NumberInputControl />
          <NumberInputIncrement aria-label={`Increase ${label}`}>
            <PlusIcon className="w-3 h-3" aria-hidden="true" />
          </NumberInputIncrement>
        </NumberInputGroup>
      </NumberInput>
    </Field>
  );
}
