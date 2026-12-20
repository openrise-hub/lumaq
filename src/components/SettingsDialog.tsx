import { Button } from "@ui-sdk/react/button";
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "@ui-sdk/react/dialog";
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
  Slider,
  SliderControl,
  SliderIndicator,
  SliderThumb,
  SliderTrack,
} from "@ui-sdk/react/slider";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/react/tabs";
import {
  CpuIcon,
  ExternalLinkIcon,
  FolderIcon,
  Settings2Icon,
  XIcon,
} from "lucide-react";
import { useState } from "react";
import { validateFilenamePrefix } from "../lib/format";
import type {
  AppConfig,
  AudioDeviceInfo,
  GlobalHotkeyBindings,
  HardwareEncoderCapabilities,
  HardwareEncoderMode,
  QualityPreset,
  SystemAudioCapability,
  VideoFormat,
} from "../types/lumaq";

interface SettingsDialogProps {
  config: AppConfig;
  inputDevices: AudioDeviceInfo[];
  outputDevices: AudioDeviceInfo[];
  systemCapability: SystemAudioCapability;
  hotkeys: GlobalHotkeyBindings;
  capabilities: HardwareEncoderCapabilities;
  disabled: boolean;
  onConfigChange: (next: AppConfig) => void;
  onPickOutputFolder: () => void;
  onRevealOutputFolder: () => void;
  onSaveHotkeys: (bindings: GlobalHotkeyBindings) => Promise<void>;
  onReprobeEncoders: () => Promise<void>;
}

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

export function SettingsDialog({
  config,
  inputDevices,
  outputDevices,
  systemCapability,
  hotkeys,
  capabilities,
  disabled,
  onConfigChange,
  onPickOutputFolder,
  onRevealOutputFolder,
  onSaveHotkeys,
  onReprobeEncoders,
}: SettingsDialogProps) {
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState("capture");
  const [draftHotkeys, setDraftHotkeys] =
    useState<GlobalHotkeyBindings>(hotkeys);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);
  const [savingHotkeys, setSavingHotkeys] = useState(false);

  const prefixError = validateFilenamePrefix(config.output.filenamePrefix);

  const handleOpenChange = (nextOpen: boolean) => {
    if (nextOpen) {
      setDraftHotkeys(hotkeys);
      setHotkeyError(null);
    }
    setOpen(nextOpen);
  };

  const handleSaveHotkeys = async () => {
    setSavingHotkeys(true);
    setHotkeyError(null);
    try {
      await onSaveHotkeys(draftHotkeys);
    } catch (err) {
      setHotkeyError(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingHotkeys(false);
    }
  };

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

  const encoderRows = [
    { name: "NVIDIA NVENC", available: capabilities.hasNvenc },
    { name: "Intel QuickSync", available: capabilities.hasQuicksync },
    { name: "AMD AMF", available: capabilities.hasAmf },
    { name: "Linux VAAPI", available: capabilities.hasVaapi },
    { name: "Apple VideoToolbox", available: capabilities.hasVideotoolbox },
    { name: "Software H.264 (libx264)", available: capabilities.hasLibx264 },
    { name: "Software VP9 (libvpx-vp9)", available: capabilities.hasVp9 },
  ];

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogTrigger
        aria-label="Settings"
        className="!h-8 !w-8 !p-0 inline-flex items-center justify-center"
      >
        <Settings2Icon className="w-3.5 h-3.5" aria-hidden="true" />
      </DialogTrigger>
      <DialogBackdrop />
      <DialogContent className="!max-w-[34rem] max-h-[86vh] overflow-y-auto">
        <div className="flex items-start justify-between gap-3 mb-3">
          <div>
            <DialogTitle className="text-sm font-semibold">
              Settings
            </DialogTitle>
            <DialogDescription className="text-xs text-[var(--text-secondary)] mt-0.5">
              Audio devices, output encoding, folder, and global shortcuts.
            </DialogDescription>
          </div>
          <DialogClose aria-label="Close settings dialog">
            <XIcon className="w-4 h-4" aria-hidden="true" />
          </DialogClose>
        </div>

        <Tabs
          value={tab}
          onValueChange={(next) => {
            if (next) {
              setTab(next);
            }
          }}
          className="flex flex-col gap-4"
        >
          <TabsList aria-label="Settings categories" className="self-start">
            <TabsTab value="capture">Output & Audio</TabsTab>
            <TabsTab value="shortcuts">Shortcuts</TabsTab>
            <TabsTab value="encoders">Encoders</TabsTab>
          </TabsList>

          <TabsPanel value="capture" className="flex flex-col gap-3.5">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Field>
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
                  Microphone device
                </FieldLabel>
                <Select
                  disabled={disabled}
                  placeholder="Default microphone"
                  value={config.audio.micDeviceId}
                  items={inputDevices.map((dev) => ({
                    value: dev.id,
                    label: dev.isDefault ? `${dev.name} (Default)` : dev.name,
                  }))}
                  onValueChange={(value) =>
                    onConfigChange({
                      ...config,
                      audio: { ...config.audio, micDeviceId: value },
                    })
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {inputDevices.map((dev) => (
                      <SelectItem key={dev.id} value={dev.id}>
                        {dev.isDefault ? `${dev.name} (Default)` : dev.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>

              <Field>
                <FieldLabel className="text-[11px] font-medium text-[var(--text-secondary)]">
                  System audio device
                </FieldLabel>
                <Select
                  disabled={disabled || !systemCapability.supported}
                  placeholder="Default output"
                  value={config.audio.systemDeviceId}
                  items={outputDevices.map((dev) => ({
                    value: dev.id,
                    label: dev.isDefault ? `${dev.name} (Default)` : dev.name,
                  }))}
                  onValueChange={(value) =>
                    onConfigChange({
                      ...config,
                      audio: { ...config.audio, systemDeviceId: value },
                    })
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {outputDevices.map((dev) => (
                      <SelectItem key={dev.id} value={dev.id}>
                        {dev.isDefault ? `${dev.name} (Default)` : dev.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Field>
                <div className="flex items-center justify-between text-[11px]">
                  <FieldLabel className="text-[var(--text-secondary)]">
                    Microphone gain
                  </FieldLabel>
                  <span className="tabular-nums text-[var(--text-secondary)]">
                    {Math.round(config.audio.micVolume * 100)}%
                  </span>
                </div>
                <Slider
                  value={Math.round(config.audio.micVolume * 100)}
                  min={0}
                  max={200}
                  step={5}
                  disabled={disabled}
                  onValueChange={(val) => {
                    const numeric = Array.isArray(val) ? (val[0] ?? 100) : val;
                    onConfigChange({
                      ...config,
                      audio: { ...config.audio, micVolume: numeric / 100 },
                    });
                  }}
                >
                  <SliderControl>
                    <SliderTrack>
                      <SliderIndicator />
                      <SliderThumb aria-label="Microphone gain" />
                    </SliderTrack>
                  </SliderControl>
                </Slider>
              </Field>

              <Field>
                <div className="flex items-center justify-between text-[11px]">
                  <FieldLabel className="text-[var(--text-secondary)]">
                    System audio gain
                  </FieldLabel>
                  <span className="tabular-nums text-[var(--text-secondary)]">
                    {Math.round(config.audio.systemVolume * 100)}%
                  </span>
                </div>
                <Slider
                  value={Math.round(config.audio.systemVolume * 100)}
                  min={0}
                  max={200}
                  step={5}
                  disabled={disabled}
                  onValueChange={(val) => {
                    const numeric = Array.isArray(val) ? (val[0] ?? 100) : val;
                    onConfigChange({
                      ...config,
                      audio: { ...config.audio, systemVolume: numeric / 100 },
                    });
                  }}
                >
                  <SliderControl>
                    <SliderTrack>
                      <SliderIndicator />
                      <SliderThumb aria-label="System audio gain" />
                    </SliderTrack>
                  </SliderControl>
                </Slider>
              </Field>
            </div>

            <Field>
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

            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
              <Field>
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

              <Field>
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

              <Field>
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
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <Field>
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

              <Field>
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

              <Field invalid={Boolean(prefixError)}>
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

            <div className="studio-subcard px-3 py-2 flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                <FolderIcon
                  className="w-3.5 h-3.5 text-[var(--text-secondary)] shrink-0"
                  aria-hidden="true"
                />
                <span
                  className="text-xs tabular-nums truncate"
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
          </TabsPanel>

          <TabsPanel value="shortcuts" className="flex flex-col gap-3">
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Field>
                <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                  Toggle recording hotkey
                </FieldLabel>
                <Input
                  value={draftHotkeys.toggleRecord}
                  onValueChange={(value) =>
                    setDraftHotkeys({ ...draftHotkeys, toggleRecord: value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                  Toggle pause hotkey
                </FieldLabel>
                <Input
                  value={draftHotkeys.togglePause}
                  onValueChange={(value) =>
                    setDraftHotkeys({ ...draftHotkeys, togglePause: value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                  Toggle webcam hotkey
                </FieldLabel>
                <Input
                  value={draftHotkeys.toggleWebcam}
                  onValueChange={(value) =>
                    setDraftHotkeys({ ...draftHotkeys, toggleWebcam: value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                  Take screenshot hotkey
                </FieldLabel>
                <Input
                  value={draftHotkeys.takeScreenshot}
                  onValueChange={(value) =>
                    setDraftHotkeys({ ...draftHotkeys, takeScreenshot: value })
                  }
                />
              </Field>
            </div>
            {hotkeyError && (
              <p className="text-xs text-[var(--accent-record)]">
                {hotkeyError}
              </p>
            )}
            <div className="flex justify-end">
              <Button
                disabled={savingHotkeys}
                onClick={() => void handleSaveHotkeys()}
                data-variant="solid"
              >
                {savingHotkeys ? "Saving..." : "Save shortcuts"}
              </Button>
            </div>
          </TabsPanel>

          <TabsPanel value="encoders" className="flex flex-col gap-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-1.5 text-xs font-medium">
                <CpuIcon className="w-3.5 h-3.5" aria-hidden="true" />
                Probed FFmpeg Encoders
              </div>
              <Button
                onClick={() => void onReprobeEncoders()}
                className="!h-7 !px-2.5 text-xs"
              >
                Re-probe FFmpeg
              </Button>
            </div>
            <div className="grid grid-cols-2 gap-1.5 text-xs">
              {encoderRows.map((row) => (
                <div
                  key={row.name}
                  className="studio-subcard px-2.5 py-1.5 flex items-center justify-between"
                >
                  <span>{row.name}</span>
                  <span
                    className={
                      row.available
                        ? "text-[var(--accent-ready)] font-medium"
                        : "text-[var(--text-secondary)]"
                    }
                  >
                    {row.available ? "Ready" : "Off"}
                  </span>
                </div>
              ))}
            </div>
          </TabsPanel>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
