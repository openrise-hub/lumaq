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
  MinusIcon,
  MonitorIcon,
  PlusIcon,
  RefreshCwIcon,
} from "lucide-react";
import type {
  AreaRegion,
  CaptureMode,
  MonitorInfo,
  TargetSelection,
  WindowInfo,
} from "../types/lumaq";

interface SourcePanelProps {
  target: TargetSelection;
  monitors: MonitorInfo[];
  windows: WindowInfo[];
  disabled: boolean;
  onTargetChange: (next: TargetSelection) => void;
  onRefreshTargets: () => void;
}

export function SourcePanel({
  target,
  monitors,
  windows,
  disabled,
  onTargetChange,
  onRefreshTargets,
}: SourcePanelProps) {
  const activeMonitor = monitors[target.monitorIndex] ?? monitors[0];
  const region: AreaRegion = target.region ?? {
    x: 120,
    y: 80,
    width: 1280,
    height: 720,
  };

  const updateRegion = (patch: Partial<AreaRegion>) => {
    const maxW = activeMonitor?.width ?? 1920;
    const maxH = activeMonitor?.height ?? 1080;
    const width = Math.max(2, Math.min(maxW, patch.width ?? region.width));
    const height = Math.max(2, Math.min(maxH, patch.height ?? region.height));
    const x = Math.max(0, Math.min(maxW - width, patch.x ?? region.x));
    const y = Math.max(0, Math.min(maxH - height, patch.y ?? region.y));
    onTargetChange({
      ...target,
      region: { x, y, width, height },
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

  const monitorWidth = activeMonitor?.width ?? 1920;
  const monitorHeight = activeMonitor?.height ?? 1080;
  const previewLeft = `${(region.x / monitorWidth) * 100}%`;
  const previewTop = `${(region.y / monitorHeight) * 100}%`;
  const previewWidth = `${Math.max(4, (region.width / monitorWidth) * 100)}%`;
  const previewHeight = `${Math.max(6, (region.height / monitorHeight) * 100)}%`;

  return (
    <section className="studio-card p-5 flex flex-col gap-5">
      <div className="flex items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold tracking-tight">Capture Source</h2>
          <p className="text-xs text-[var(--text-secondary)] mt-0.5">
            Select a display, application window, or custom screen region.
          </p>
        </div>
        <Button
          disabled={disabled}
          onClick={onRefreshTargets}
          aria-label="Refresh capture sources"
          className="inline-flex items-center gap-1.5 text-xs"
        >
          <RefreshCwIcon className="w-3.5 h-3.5" aria-hidden="true" />
        </Button>
      </div>

      <Field>
        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
          Capture mode
        </FieldLabel>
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

      {target.mode !== "window" && (
        <div className="flex flex-col gap-2.5">
          <span className="text-xs font-medium text-[var(--text-secondary)]">
            Display
          </span>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            {monitors.map((monitor, index) => {
              const selected = target.monitorIndex === index;
              return (
                <Button
                  key={`${monitor.id}-${monitor.name}`}
                  disabled={disabled}
                  onClick={() =>
                    onTargetChange({ ...target, monitorIndex: index })
                  }
                  className={`!h-auto p-3.5 rounded-lg text-left flex flex-col items-start gap-1.5 border ${
                    selected
                      ? "!border-[var(--ui-primary)] !bg-[var(--surface-elevated)]"
                      : "!border-[var(--surface-border)] !bg-transparent"
                  }`}
                >
                  <div className="w-full flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold truncate">
                      {monitor.name}
                    </span>
                    {monitor.isPrimary && (
                      <span className="text-[10px] uppercase tracking-wider px-1.5 py-0.5 rounded bg-[var(--ui-muted)] text-[var(--text-secondary)]">
                        Primary
                      </span>
                    )}
                  </div>
                  <span className="text-xs tabular-nums text-[var(--text-secondary)]">
                    {monitor.width} x {monitor.height} ({monitor.scaleFactor}x)
                  </span>
                </Button>
              );
            })}
          </div>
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
        <div className="flex flex-col gap-4">
          <div className="studio-subcard p-3">
            <div className="flex items-center justify-between text-xs text-[var(--text-secondary)] mb-2">
              <span>Visual Bounds Preview</span>
              <span className="tabular-nums">
                {region.width} x {region.height} at ({region.x}, {region.y})
              </span>
            </div>
            <div className="relative w-full aspect-video rounded border border-[var(--surface-border)] bg-[var(--surface-canvas)] overflow-hidden">
              <div
                style={{
                  left: previewLeft,
                  top: previewTop,
                  width: previewWidth,
                  height: previewHeight,
                }}
                className="absolute border-2 border-[var(--accent-record)] bg-[var(--accent-record)]/15 rounded-xs"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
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
      <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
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
