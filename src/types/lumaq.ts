export type CaptureMode = "fullScreen" | "window" | "area";

export type VideoFormat = "mp4" | "mkv" | "webm" | "gif";

export type QualityPreset = "ultra" | "high" | "medium" | "low";

export type HardwareEncoderMode =
  | "auto"
  | "nvenc"
  | "quickSync"
  | "amf"
  | "vaapi"
  | "videoToolbox"
  | "softwareCpu";

export type WebcamShape = "circle" | "roundedRectangle" | "square";

export type CaptureProfileId =
  | "crispDemo"
  | "quickShare"
  | "webClip"
  | "snippetGif";

export interface AreaRegion {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AreaOverlayContext {
  monitorIndex: number;
  monitorWidth: number;
  monitorHeight: number;
  backdropPath: string | null;
  initialRegion: AreaRegion | null;
}

export interface AreaSelectionPayload {
  config: AppConfig;
  startImmediately: boolean;
}

export interface TargetSelection {
  mode: CaptureMode;
  monitorIndex: number;
  windowId: string | null;
  windowTitle: string | null;
  region: AreaRegion | null;
}

export interface VideoSettings {
  fps: number;
  showCursor: boolean;
  quality: QualityPreset;
  encoder: HardwareEncoderMode;
  scaleFactor: number;
}

export interface AudioSettings {
  micEnabled: boolean;
  micDeviceId: string | null;
  micVolume: number;
  systemAudioEnabled: boolean;
  systemDeviceId: string | null;
  systemVolume: number;
}

export interface WebcamPipSettings {
  enabled: boolean;
  deviceId: string | null;
  width: number;
  height: number;
  x: number;
  y: number;
  shape: WebcamShape;
  mirror: boolean;
  borderColor: string;
  borderWidth: number;
}

export interface OverlayEffectsSettings {
  showMouseClicks: boolean;
  clickRippleColor: string;
  showCursorHalo: boolean;
  showKeystrokes: boolean;
  keycastPositionBottom: boolean;
  magnifierEnabled: boolean;
  magnifierScale: number;
}

export interface OutputSettings {
  outputDir: string;
  format: VideoFormat;
  filenamePrefix: string;
  countdownSeconds: number;
  autoStopMinutes: number | null;
  minDiskSpaceMb: number;
}

export interface AppConfig {
  target: TargetSelection;
  video: VideoSettings;
  audio: AudioSettings;
  webcam: WebcamPipSettings;
  effects: OverlayEffectsSettings;
  output: OutputSettings;
}

export type RecordingState =
  | { status: "idle" }
  | { status: "armed" }
  | { status: "countdown"; remaining_seconds: number }
  | {
      status: "recording";
      started_at: string;
      output_path: string;
      paused_duration_ms: number;
    }
  | {
      status: "paused";
      started_at: string;
      paused_at: string;
      output_path: string;
      paused_duration_ms: number;
    }
  | { status: "finalizing"; output_path: string }
  | {
      status: "completed";
      output_path: string;
      duration_seconds: number;
      file_size_bytes: number;
    }
  | { status: "failed"; error: string };

export interface RecordingStats {
  elapsedSeconds: number;
  framesCaptured: number;
  framesDropped: number;
  currentFps: number;
  fileSizeBytes: number;
  micDb: number;
  systemDb: number;
  diskFreeMb: number;
}

export interface AudioLevelPayload {
  micDb: number;
  systemDb: number;
}

export interface ScreenshotResult {
  path: string;
  copiedToClipboard: boolean;
}

export interface MonitorInfo {
  id: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isPrimary: boolean;
  scaleFactor: number;
}

export interface WindowInfo {
  id: string;
  title: string;
  appName: string;
  x: number;
  y: number;
  width: number;
  height: number;
  isMinimized: boolean;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  isDefault: boolean;
  channels: number;
  defaultSampleRate: number;
}

export interface SystemAudioCapability {
  supported: boolean;
  backend: string;
  reason: string | null;
}

export interface HardwareEncoderCapabilities {
  hasNvenc: boolean;
  hasQuicksync: boolean;
  hasAmf: boolean;
  hasVaapi: boolean;
  hasVideotoolbox: boolean;
  hasLibx264: boolean;
  hasVp9: boolean;
  ffmpegInstalled: boolean;
  ffmpegPath: string | null;
}

export interface EncodingSummary {
  outputPath: string;
  framesWritten: number;
  bytesWritten: number;
  hasAudio: boolean;
}

export interface RecordingFileInfo {
  name: string;
  path: string;
  sizeBytes: number;
  modifiedMs: number;
  format: string;
}

export interface GlobalHotkeyBindings {
  toggleRecord: string;
  togglePause: string;
  toggleWebcam: string;
  takeScreenshot: string;
}

export type CoreEvent =
  | { type: "stateChanged"; payload: RecordingState }
  | { type: "statsUpdated"; payload: RecordingStats }
  | { type: "warning"; payload: string }
  | { type: "error"; payload: string };
