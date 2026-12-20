import { Button } from "@ui-sdk/react/button";
import { Field, FieldLabel } from "@ui-sdk/react/field";
import {
  Meter,
  MeterIndicator,
  MeterLabel,
  MeterTrack,
} from "@ui-sdk/react/meter";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import { Switch, SwitchThumb } from "@ui-sdk/react/switch";
import {
  AppWindowIcon,
  CircleDotIcon,
  CropIcon,
  CrosshairIcon,
  MicIcon,
  MonitorIcon,
  RefreshCwIcon,
  Volume2Icon,
} from "lucide-react";
import { dbToMeterPercent } from "../lib/format";
import type {
  AppConfig,
  CaptureProfileId,
  MonitorInfo,
  QualityPreset,
  SystemAudioCapability,
  VideoFormat,
  WindowInfo,
} from "../types/lumaq";

interface CaptureBarProps {
  config: AppConfig;
  monitors: MonitorInfo[];
  windows: WindowInfo[];
  systemCapability: SystemAudioCapability;
  micDb: number;
  systemDb: number;
  disabled: boolean;
  recordDisabled: boolean;
  onConfigChange: (next: AppConfig) => void;
  onRefreshTargets: () => void;
  onOpenAreaSelector: () => void;
  onStartRecording: () => void;
}

interface CaptureProfileOption {
  value: CaptureProfileId;
  label: string;
  format: VideoFormat;
  quality: QualityPreset;
  fps: number;
  scaleFactor: number;
}

const PROFILE_OPTIONS: CaptureProfileOption[] = [
  {
    value: "crispDemo",
    label: "Demo (MP4 60p)",
    format: "mp4",
    quality: "high",
    fps: 60,
    scaleFactor: 1,
  },
  {
    value: "quickShare",
    label: "Share (MP4 30p)",
    format: "mp4",
    quality: "medium",
    fps: 30,
    scaleFactor: 0.75,
  },
  {
    value: "webClip",
    label: "Web (WebM 30p)",
    format: "webm",
    quality: "high",
    fps: 30,
    scaleFactor: 1,
  },
  {
    value: "snippetGif",
    label: "GIF (15p)",
    format: "gif",
    quality: "medium",
    fps: 15,
    scaleFactor: 0.5,
  },
];

function detectActiveProfile(config: AppConfig): string {
  const matched = PROFILE_OPTIONS.find(
    (item) =>
      item.format === config.output.format &&
      item.quality === config.video.quality &&
      item.fps === config.video.fps &&
      Math.abs(item.scaleFactor - config.video.scaleFactor) < 0.01,
  );
  return matched ? matched.value : "custom";
}

export function CaptureBar({
  config,
  monitors,
  windows,
  systemCapability,
  micDb,
  systemDb,
  disabled,
  recordDisabled,
  onConfigChange,
  onRefreshTargets,
  onOpenAreaSelector,
  onStartRecording,
}: CaptureBarProps) {
  const { target, audio } = config;
  const activeMonitor = monitors[target.monitorIndex] ?? monitors[0];
  const micPercent = audio.micEnabled ? dbToMeterPercent(micDb) : 0;
  const sysPercent = audio.systemAudioEnabled ? dbToMeterPercent(systemDb) : 0;
  const activeProfile = detectActiveProfile(config);

  const profileSelectItems =
    activeProfile === "custom"
      ? [
          ...PROFILE_OPTIONS.map((p) => ({ value: p.value, label: p.label })),
          {
            value: "custom",
            label: `${config.output.format.toUpperCase()} ${config.video.fps}p`,
          },
        ]
      : PROFILE_OPTIONS.map((p) => ({ value: p.value, label: p.label }));

  const selectFullScreen = () => {
    onConfigChange({
      ...config,
      target: { ...target, mode: "fullScreen" },
    });
  };

  const selectWindowMode = () => {
    const firstWindow = !target.windowId ? windows[0] : undefined;
    onConfigChange({
      ...config,
      target: {
        ...target,
        mode: "window",
        windowId: firstWindow ? firstWindow.id : target.windowId,
        windowTitle: firstWindow ? firstWindow.title : target.windowTitle,
      },
    });
  };

  const selectAreaMode = () => {
    onConfigChange({
      ...config,
      target: { ...target, mode: "area" },
    });
    onOpenAreaSelector();
  };

  const activeWindowTitle =
    windows.find((w) => w.id === target.windowId)?.appName ??
    target.windowTitle ??
    "Pick window";

  return (
    <div className="max-w-[680px] mx-auto w-full flex flex-col gap-3">
      <div className="grid grid-cols-3 gap-2.5">
        <Button
          disabled={disabled}
          onClick={selectFullScreen}
          className={`!h-auto p-4 rounded-xl flex flex-col items-center justify-center gap-2 border ${
            target.mode === "fullScreen"
              ? "!border-[var(--ui-primary)] !bg-[var(--surface-panel)] shadow-md"
              : "!border-[var(--surface-border)] !bg-[var(--surface-panel)]/55 hover:!bg-[var(--surface-panel)]"
          }`}
        >
          <MonitorIcon className="w-5 h-5" aria-hidden="true" />
          <div className="flex flex-col items-center gap-0.5">
            <span className="text-xs font-semibold">Full Screen</span>
            <span className="text-[11px] text-[var(--text-secondary)] tabular-nums">
              {activeMonitor
                ? `${activeMonitor.width} x ${activeMonitor.height}`
                : "Display"}
            </span>
          </div>
        </Button>

        <Button
          disabled={disabled}
          onClick={selectWindowMode}
          className={`!h-auto p-4 rounded-xl flex flex-col items-center justify-center gap-2 border ${
            target.mode === "window"
              ? "!border-[var(--ui-primary)] !bg-[var(--surface-panel)] shadow-md"
              : "!border-[var(--surface-border)] !bg-[var(--surface-panel)]/55 hover:!bg-[var(--surface-panel)]"
          }`}
        >
          <AppWindowIcon className="w-5 h-5" aria-hidden="true" />
          <div className="flex flex-col items-center gap-0.5 max-w-full">
            <span className="text-xs font-semibold">Window</span>
            <span className="text-[11px] text-[var(--text-secondary)] truncate max-w-[140px]">
              {activeWindowTitle}
            </span>
          </div>
        </Button>

        <Button
          disabled={disabled}
          onClick={selectAreaMode}
          className={`!h-auto p-4 rounded-xl flex flex-col items-center justify-center gap-2 border ${
            target.mode === "area"
              ? "!border-[var(--accent-record)] !bg-[var(--surface-panel)] shadow-md"
              : "!border-[var(--surface-border)] !bg-[var(--surface-panel)]/55 hover:!bg-[var(--surface-panel)]"
          }`}
        >
          <CropIcon
            className={`w-5 h-5 ${
              target.mode === "area" ? "text-[var(--accent-record)]" : ""
            }`}
            aria-hidden="true"
          />
          <div className="flex flex-col items-center gap-0.5">
            <span className="text-xs font-semibold">Select Area</span>
            <span className="text-[11px] text-[var(--text-secondary)] tabular-nums">
              {target.mode === "area" && target.region
                ? `${target.region.width} x ${target.region.height}`
                : "Drag on screen"}
            </span>
          </div>
        </Button>
      </div>

      {target.mode === "fullScreen" && monitors.length > 1 && (
        <div className="studio-card px-3 py-2 flex items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {monitors.map((monitor, index) => {
              const selected = target.monitorIndex === index;
              return (
                <Button
                  key={`${monitor.id}-${monitor.name}`}
                  disabled={disabled}
                  onClick={() =>
                    onConfigChange({
                      ...config,
                      target: { ...target, monitorIndex: index },
                    })
                  }
                  className={`!h-7 !px-2.5 text-xs border ${
                    selected
                      ? "!border-[var(--ui-primary)] !bg-[var(--surface-elevated)]"
                      : "!border-transparent !bg-transparent"
                  }`}
                >
                  {monitor.name}
                </Button>
              );
            })}
          </div>
          <Button
            disabled={disabled}
            onClick={onRefreshTargets}
            aria-label="Refresh capture sources"
            className="!h-7 !w-7 !p-0 shrink-0 inline-flex items-center justify-center"
          >
            <RefreshCwIcon className="w-3.5 h-3.5" aria-hidden="true" />
          </Button>
        </div>
      )}

      {target.mode === "window" && (
        <div className="studio-card px-3 py-2 flex items-center gap-2">
          <Field className="flex-1">
            <FieldLabel className="sr-only">Target window</FieldLabel>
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
                onConfigChange({
                  ...config,
                  target: {
                    ...target,
                    windowId: value,
                    windowTitle: found?.title ?? null,
                  },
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
          <Button
            disabled={disabled}
            onClick={onRefreshTargets}
            aria-label="Refresh capture sources"
            className="!h-8 !w-8 !p-0 shrink-0 inline-flex items-center justify-center"
          >
            <RefreshCwIcon className="w-3.5 h-3.5" aria-hidden="true" />
          </Button>
        </div>
      )}

      {target.mode === "area" && (
        <div className="studio-card px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs">
            <span className="w-2 h-2 rounded-full bg-[var(--accent-record)]" />
            <span className="font-medium">On-screen region</span>
            {target.region && (
              <span className="text-[var(--text-secondary)] tabular-nums">
                {target.region.width} x {target.region.height}
              </span>
            )}
          </div>
          <Button
            disabled={disabled}
            onClick={onOpenAreaSelector}
            className="!h-7 !px-2.5 text-xs inline-flex items-center gap-1.5"
          >
            <CrosshairIcon
              className="w-3.5 h-3.5 text-[var(--accent-record)]"
              aria-hidden="true"
            />
            Select on Screen
          </Button>
        </div>
      )}

      <div className="studio-card p-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2">
            <Field className="!flex-row items-center gap-1.5">
              <FieldLabel className="sr-only">Enable microphone</FieldLabel>
              <Switch
                checked={audio.micEnabled}
                disabled={disabled}
                onCheckedChange={(checked) =>
                  onConfigChange({
                    ...config,
                    audio: { ...audio, micEnabled: checked },
                  })
                }
              >
                <SwitchThumb />
              </Switch>
            </Field>
            <MicIcon
              className={`w-3.5 h-3.5 ${
                audio.micEnabled
                  ? "text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)]"
              }`}
              aria-hidden="true"
            />
            <div className="w-12">
              <Meter value={micPercent} min={0} max={100}>
                <MeterLabel className="sr-only">Microphone level</MeterLabel>
                <MeterTrack>
                  <MeterIndicator />
                </MeterTrack>
              </Meter>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <Field className="!flex-row items-center gap-1.5">
              <FieldLabel className="sr-only">Enable system audio</FieldLabel>
              <Switch
                checked={audio.systemAudioEnabled}
                disabled={disabled || !systemCapability.supported}
                onCheckedChange={(checked) =>
                  onConfigChange({
                    ...config,
                    audio: { ...audio, systemAudioEnabled: checked },
                  })
                }
              >
                <SwitchThumb />
              </Switch>
            </Field>
            <Volume2Icon
              className={`w-3.5 h-3.5 ${
                audio.systemAudioEnabled
                  ? "text-[var(--text-primary)]"
                  : "text-[var(--text-secondary)]"
              }`}
              aria-hidden="true"
            />
            <div className="w-12">
              <Meter value={sysPercent} min={0} max={100}>
                <MeterLabel className="sr-only">System audio level</MeterLabel>
                <MeterTrack>
                  <MeterIndicator />
                </MeterTrack>
              </Meter>
            </div>
          </div>

          <div className="w-36">
            <Field>
              <FieldLabel className="sr-only">Capture preset</FieldLabel>
              <Select
                disabled={disabled}
                value={activeProfile}
                items={profileSelectItems}
                onValueChange={(value) => {
                  const chosen = PROFILE_OPTIONS.find(
                    (item) => item.value === value,
                  );
                  if (!chosen) {
                    return;
                  }
                  onConfigChange({
                    ...config,
                    output: { ...config.output, format: chosen.format },
                    video: {
                      ...config.video,
                      quality: chosen.quality,
                      fps: chosen.fps,
                      scaleFactor: chosen.scaleFactor,
                    },
                  });
                }}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {profileSelectItems.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                      {item.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </div>
        </div>

        <Button
          className="record-cta inline-flex items-center gap-2 text-xs shrink-0"
          disabled={recordDisabled}
          onClick={onStartRecording}
        >
          <CircleDotIcon className="w-4 h-4" aria-hidden="true" />
          Start Recording
        </Button>
      </div>
    </div>
  );
}
