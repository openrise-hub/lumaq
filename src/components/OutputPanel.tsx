import { Button } from "@ui-sdk/react/button";
import {
  Collapsible,
  CollapsiblePanel,
  CollapsibleTrigger,
} from "@ui-sdk/react/collapsible";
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
import {
  ChevronDownIcon,
  ExternalLinkIcon,
  FolderIcon,
} from "lucide-react";
import { useState } from "react";
import { validateFilenamePrefix } from "../lib/format";
import type {
  AppConfig,
  CaptureProfileId,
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
  onPickOutputFolder: () => void;
  onRevealOutputFolder: () => void;
}

interface CaptureProfileSpec {
  id: CaptureProfileId;
  label: string;
  hint: string;
  format: VideoFormat;
  quality: QualityPreset;
  fps: number;
  scaleFactor: number;
}

const CAPTURE_PROFILES: CaptureProfileSpec[] = [
  {
    id: "crispDemo",
    label: "Crisp Demo",
    hint: "MP4 60p",
    format: "mp4",
    quality: "high",
    fps: 60,
    scaleFactor: 1,
  },
  {
    id: "quickShare",
    label: "Quick Share",
    hint: "MP4 30p",
    format: "mp4",
    quality: "medium",
    fps: 30,
    scaleFactor: 0.75,
  },
  {
    id: "webClip",
    label: "Web Clip",
    hint: "WebM 30p",
    format: "webm",
    quality: "high",
    fps: 30,
    scaleFactor: 1,
  },
  {
    id: "snippetGif",
    label: "Snippet GIF",
    hint: "GIF 15p",
    format: "gif",
    quality: "medium",
    fps: 15,
    scaleFactor: 0.5,
  },
];

const QUALITY_OPTIONS: { value: QualityPreset; label: string }[] = [
  { value: "ultra", label: "Ultra (CRF 16)" },
  { value: "high", label: "High (CRF 20)" },
  { value: "medium", label: "Medium (CRF 24)" },
  { value: "low", label: "Low (CRF 28)" },
];

const FPS_OPTIONS = [
  { value: "15", label: "15 FPS" },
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
  onPickOutputFolder,
  onRevealOutputFolder,
}: OutputPanelProps) {
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const prefixError = validateFilenamePrefix(config.output.filenamePrefix);
  const effectiveAdvancedOpen = advancedOpen || Boolean(prefixError);

  const encoderOptions: { value: HardwareEncoderMode; label: string }[] = [
    { value: "auto", label: "Auto (Best available)" },
    {
      value: "nvenc",
      label: capabilities.hasNvenc
        ? "NVIDIA NVENC"
        : "NVIDIA NVENC (Unavailable)",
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

  const applyProfile = (profile: CaptureProfileSpec) => {
    onConfigChange({
      ...config,
      output: {
        ...config.output,
        format: profile.format,
      },
      video: {
        ...config.video,
        quality: profile.quality,
        fps: profile.fps,
        scaleFactor: profile.scaleFactor,
      },
    });
  };

  return (
    <section className="studio-divider p-4 flex flex-col gap-3">
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {CAPTURE_PROFILES.map((profile) => {
          const matches =
            config.output.format === profile.format &&
            config.video.quality === profile.quality &&
            config.video.fps === profile.fps &&
            Math.abs(config.video.scaleFactor - profile.scaleFactor) < 0.01;
          return (
            <Button
              key={profile.id}
              disabled={disabled}
              onClick={() => applyProfile(profile)}
              className={`!h-auto px-3 py-2 rounded-lg text-left flex flex-col items-start gap-0.5 border ${
                matches
                  ? "!border-[var(--ui-primary)] !bg-[var(--surface-elevated)]"
                  : "!border-[var(--surface-border)] !bg-transparent"
              }`}
            >
              <span className="text-xs font-semibold leading-tight">
                {profile.label}
              </span>
              <span className="text-[11px] text-[var(--text-secondary)] tabular-nums">
                {profile.hint}
              </span>
            </Button>
          );
        })}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 studio-subcard px-3 py-2">
        <div className="flex items-center gap-2 min-w-0">
          <FolderIcon
            className="w-3.5 h-3.5 text-[var(--text-secondary)] shrink-0"
            aria-hidden="true"
          />
          <span
            className="text-xs tabular-nums truncate text-[var(--text-primary)]"
            title={config.output.outputDir}
          >
            {config.output.outputDir}
          </span>
        </div>
        <div className="flex items-center gap-1.5 shrink-0">
          <Button
            disabled={disabled}
            onClick={onPickOutputFolder}
            aria-label="Choose output folder"
            className="!h-7 !px-2 text-xs"
          >
            Change
          </Button>
          <Button
            onClick={onRevealOutputFolder}
            aria-label="Reveal output folder"
            className="!h-7 !px-2 text-xs inline-flex items-center gap-1"
          >
            <ExternalLinkIcon className="w-3 h-3" aria-hidden="true" />
            Open
          </Button>
        </div>
      </div>

      <Collapsible
        open={effectiveAdvancedOpen}
        onOpenChange={(next) => setAdvancedOpen(next)}
      >
        <CollapsibleTrigger>
          <span>Advanced settings</span>
          <ChevronDownIcon
            className="w-4 h-4 text-[var(--text-secondary)] collapsible-chevron"
            aria-hidden="true"
          />
        </CollapsibleTrigger>
        <CollapsiblePanel keepMounted>
          <div className="pt-3 flex flex-col gap-3">
            <div className="grid grid-cols-1 sm:grid-cols-12 gap-3">
              <Field className="sm:col-span-6">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

              <Field className="sm:col-span-3">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

              <Field className="sm:col-span-3">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

            <div className="grid grid-cols-1 sm:grid-cols-12 gap-3">
              <Field className="sm:col-span-4">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

              <Field className="sm:col-span-3">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

              <Field className="sm:col-span-2">
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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

              <Field className="sm:col-span-3" invalid={Boolean(prefixError)}>
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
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
            </div>
          </div>
        </CollapsiblePanel>
      </Collapsible>
    </section>
  );
}
