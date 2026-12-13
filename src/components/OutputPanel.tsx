import { Field, FieldError, FieldLabel } from "@ui-sdk/react/field";
import { Input } from "@ui-sdk/react/input";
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
import { validateFilenamePrefix } from "../lib/format";
import type {
  AppConfig,
  HardwareEncoderCapabilities,
  HardwareEncoderMode,
  QualityPreset,
  VideoFormat,
} from "../types/lumaq";

interface OutputPanelProps {
  config: AppConfig;
  capabilities: HardwareEncoderCapabilities;
  disabled: boolean;
  onConfigChange: (next: AppConfig) => void;
}

const QUALITY_OPTIONS: { value: QualityPreset; label: string }[] = [
  { value: "ultra", label: "Ultra (CRF 16)" },
  { value: "high", label: "High (CRF 20)" },
  { value: "medium", label: "Medium (CRF 24)" },
  { value: "low", label: "Low (CRF 28)" },
];

const FPS_OPTIONS = [
  { value: "24", label: "24 FPS" },
  { value: "30", label: "30 FPS" },
  { value: "60", label: "60 FPS" },
  { value: "120", label: "120 FPS" },
];

const SCALE_OPTIONS = [
  { value: "1", label: "100% Native" },
  { value: "0.75", label: "75% Scaled" },
  { value: "0.5", label: "50% Compact" },
];

const COUNTDOWN_OPTIONS = [
  { value: "0", label: "Instant (0s)" },
  { value: "3", label: "3 seconds" },
  { value: "5", label: "5 seconds" },
];

export function OutputPanel({
  config,
  capabilities,
  disabled,
  onConfigChange,
}: OutputPanelProps) {
  const prefixError = validateFilenamePrefix(config.output.filenamePrefix);

  const encoderOptions: { value: HardwareEncoderMode; label: string }[] = [
    { value: "auto", label: "Auto (Best available)" },
    {
      value: "nvenc",
      label: capabilities.hasNvenc ? "NVIDIA NVENC" : "NVIDIA NVENC (Unavailable)",
    },
    {
      value: "quickSync",
      label: capabilities.hasQuicksync
        ? "Intel QuickSync"
        : "Intel QuickSync (Unavailable)",
    },
    {
      value: "amf",
      label: capabilities.hasAmf ? "AMD AMF" : "AMD AMF (Unavailable)",
    },
    {
      value: "vaapi",
      label: capabilities.hasVaapi ? "Linux VAAPI" : "Linux VAAPI (Unavailable)",
    },
    {
      value: "videoToolbox",
      label: capabilities.hasVideotoolbox
        ? "Apple VideoToolbox"
        : "Apple VideoToolbox (Unavailable)",
    },
    { value: "softwareCpu", label: "Software CPU (libx264 / VP9)" },
  ];

  return (
    <aside className="studio-card p-5 flex flex-col gap-4">
      <div>
        <h2 className="text-sm font-semibold tracking-tight">Output & Encoder</h2>
        <p className="text-xs text-[var(--text-secondary)] mt-0.5">
          Configure container format, bitrate quality, and hardware acceleration.
        </p>
      </div>

      <Field>
        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
          Output format
        </FieldLabel>
        <SegmentedControl
          value={config.output.format}
          disabled={disabled}
          onValueChange={(value) => {
            if (
              value === "mp4" ||
              value === "mkv" ||
              value === "webm" ||
              value === "gif"
            ) {
              const format: VideoFormat = value;
              onConfigChange({
                ...config,
                output: { ...config.output, format },
              });
            }
          }}
        >
          <SegmentedControlIndicator />
          <SegmentedControlItem value="mp4">MP4</SegmentedControlItem>
          <SegmentedControlItem value="mkv">MKV</SegmentedControlItem>
          <SegmentedControlItem value="webm">WebM</SegmentedControlItem>
          <SegmentedControlItem value="gif">GIF</SegmentedControlItem>
        </SegmentedControl>
      </Field>

      <div className="grid grid-cols-2 gap-3">
        <Field>
          <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
            Quality preset
          </FieldLabel>
          <Select
            disabled={disabled}
            value={config.video.quality}
            items={QUALITY_OPTIONS}
            onValueChange={(value) => {
              if (
                value === "ultra" ||
                value === "high" ||
                value === "medium" ||
                value === "low"
              ) {
                onConfigChange({
                  ...config,
                  video: { ...config.video, quality: value },
                });
              }
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {QUALITY_OPTIONS.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>

        <Field>
          <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
            Frame rate
          </FieldLabel>
          <Select
            disabled={disabled}
            value={String(config.video.fps)}
            items={FPS_OPTIONS}
            onValueChange={(value) => {
              const parsed = Number(value);
              if (Number.isFinite(parsed) && parsed > 0) {
                onConfigChange({
                  ...config,
                  video: { ...config.video, fps: parsed },
                });
              }
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {FPS_OPTIONS.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      </div>

      <Field>
        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
          Hardware encoder
        </FieldLabel>
        <Select
          disabled={disabled || config.output.format === "gif"}
          value={config.video.encoder}
          items={encoderOptions}
          onValueChange={(value) => {
            if (value) {
              onConfigChange({
                ...config,
                video: {
                  ...config.video,
                  encoder: value as HardwareEncoderMode,
                },
              });
            }
          }}
        >
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {encoderOptions.map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <div className="grid grid-cols-2 gap-3">
        <Field>
          <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
            Output scale
          </FieldLabel>
          <Select
            disabled={disabled}
            value={String(config.video.scaleFactor)}
            items={SCALE_OPTIONS}
            onValueChange={(value) => {
              const parsed = Number(value);
              if (Number.isFinite(parsed) && parsed > 0) {
                onConfigChange({
                  ...config,
                  video: { ...config.video, scaleFactor: parsed },
                });
              }
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {SCALE_OPTIONS.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>

        <Field>
          <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
            Countdown timer
          </FieldLabel>
          <Select
            disabled={disabled}
            value={String(config.output.countdownSeconds)}
            items={COUNTDOWN_OPTIONS}
            onValueChange={(value) => {
              const parsed = Number(value);
              if (Number.isFinite(parsed) && parsed >= 0) {
                onConfigChange({
                  ...config,
                  output: { ...config.output, countdownSeconds: parsed },
                });
              }
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {COUNTDOWN_OPTIONS.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      </div>

      <Field invalid={Boolean(prefixError)}>
        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
          Filename prefix
        </FieldLabel>
        <Input
          disabled={disabled}
          value={config.output.filenamePrefix}
          onValueChange={(value) =>
            onConfigChange({
              ...config,
              output: { ...config.output, filenamePrefix: value },
            })
          }
          placeholder="Lumaq_Recording"
        />
        {prefixError && (
          <FieldError className="text-xs text-[var(--accent-record)] mt-1">
            {prefixError}
          </FieldError>
        )}
      </Field>

      <div className="studio-subcard px-3.5 py-2.5 flex items-center justify-between text-xs">
        <span className="text-[var(--text-secondary)]">Destination</span>
        <span
          className="tabular-nums truncate max-w-[14rem]"
          title={config.output.outputDir}
        >
          {config.output.outputDir}
        </span>
      </div>
    </aside>
  );
}
