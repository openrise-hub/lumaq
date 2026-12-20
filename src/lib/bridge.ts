import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppConfig,
  AreaOverlayContext,
  AreaRegion,
  AreaSelectionPayload,
  AudioDeviceInfo,
  AudioLevelPayload,
  CoreEvent,
  EncodingSummary,
  GlobalHotkeyBindings,
  HardwareEncoderCapabilities,
  MonitorInfo,
  RecordingFileInfo,
  RecordingState,
  RecordingStats,
  ScreenshotResult,
  SystemAudioCapability,
  WindowInfo,
} from "../types/lumaq";

export interface LumaqBridge {
  isDesktop: boolean;
  getAreaOverlayContext(): Promise<AreaOverlayContext | null>;
  getConfig(): Promise<AppConfig>;
  updateConfig(config: AppConfig): Promise<AppConfig>;
  getState(): Promise<RecordingState>;
  getStats(): Promise<RecordingStats>;
  getMonitors(): Promise<MonitorInfo[]>;
  getWindows(): Promise<WindowInfo[]>;
  getInputDevices(): Promise<AudioDeviceInfo[]>;
  getOutputDevices(): Promise<AudioDeviceInfo[]>;
  getSystemAudioCapability(): Promise<SystemAudioCapability>;
  getEncoderCapabilities(): Promise<HardwareEncoderCapabilities>;
  startAudioMonitor(): Promise<void>;
  stopAudioMonitor(): Promise<void>;
  startRecording(): Promise<string>;
  pauseRecording(): Promise<void>;
  resumeRecording(): Promise<void>;
  stopRecording(): Promise<EncodingSummary>;
  takeScreenshot(): Promise<ScreenshotResult>;
  pickOutputFolder(): Promise<string | null>;
  revealInFolder(filePath?: string | null): Promise<void>;
  openAreaSelector(): Promise<void>;
  completeAreaSelection(
    region: AreaRegion,
    startImmediately?: boolean,
  ): Promise<AppConfig>;
  cancelAreaSelection(): Promise<void>;
  setCompactMode(compact: boolean): Promise<void>;
  listRecordings(): Promise<RecordingFileInfo[]>;
  trimRecording(
    inputPath: string,
    startSeconds: number,
    endSeconds: number,
  ): Promise<RecordingFileInfo>;
  deleteRecording(filePath: string): Promise<void>;
  getHotkeys(): Promise<GlobalHotkeyBindings>;
  updateHotkeys(bindings: GlobalHotkeyBindings): Promise<GlobalHotkeyBindings>;
  resolveMediaUrl(filePath: string): string | null;
  subscribeCoreEvents(listener: (event: CoreEvent) => void): Promise<() => void>;
  subscribeHotkeys(listener: (action: string) => void): Promise<() => void>;
  subscribeAudioLevels(
    listener: (levels: AudioLevelPayload) => void,
  ): Promise<() => void>;
  subscribeAreaSelected(
    listener: (payload: AreaSelectionPayload) => void,
  ): Promise<() => void>;
  subscribeScreenshotSaved(
    listener: (result: ScreenshotResult) => void,
  ): Promise<() => void>;
  subscribeTrayActions(listener: (action: string) => void): Promise<() => void>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

const PREVIEW_CONFIG_STORAGE_KEY = "lumaq.preview.config.v1";
const PREVIEW_HOTKEYS_STORAGE_KEY = "lumaq.preview.hotkeys.v1";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export function createDefaultConfig(): AppConfig {
  return {
    target: {
      mode: "fullScreen",
      monitorIndex: 0,
      windowId: null,
      windowTitle: null,
      region: { x: 120, y: 80, width: 1280, height: 720 },
    },
    video: {
      fps: 60,
      showCursor: true,
      quality: "high",
      encoder: "auto",
      scaleFactor: 1,
    },
    audio: {
      micEnabled: true,
      micDeviceId: "Studio USB Microphone",
      micVolume: 1,
      systemAudioEnabled: true,
      systemDeviceId: "Speakers (WASAPI)",
      systemVolume: 0.85,
    },
    webcam: {
      enabled: false,
      deviceId: null,
      width: 240,
      height: 240,
      x: 40,
      y: 40,
      shape: "circle",
      mirror: true,
      borderColor: "#E5484D",
      borderWidth: 3,
    },
    effects: {
      showMouseClicks: true,
      clickRippleColor: "#38BDF8",
      showCursorHalo: false,
      showKeystrokes: false,
      keycastPositionBottom: true,
      magnifierEnabled: false,
      magnifierScale: 2,
    },
    output: {
      outputDir: "./recordings",
      format: "mp4",
      filenamePrefix: "Lumaq_Recording",
      countdownSeconds: 3,
      autoStopMinutes: null,
      minDiskSpaceMb: 500,
    },
  };
}

function createTauriBridge(): LumaqBridge {
  return {
    isDesktop: true,
    getAreaOverlayContext: () =>
      invoke<AreaOverlayContext | null>("get_area_overlay_context"),
    getConfig: () => invoke<AppConfig>("get_config"),
    updateConfig: (config) => invoke<AppConfig>("update_config", { config }),
    getState: () => invoke<RecordingState>("get_state"),
    getStats: () => invoke<RecordingStats>("get_stats"),
    getMonitors: () => invoke<MonitorInfo[]>("get_monitors"),
    getWindows: () => invoke<WindowInfo[]>("get_windows"),
    getInputDevices: () => invoke<AudioDeviceInfo[]>("get_input_devices"),
    getOutputDevices: () => invoke<AudioDeviceInfo[]>("get_output_devices"),
    getSystemAudioCapability: () =>
      invoke<SystemAudioCapability>("get_system_audio_capability"),
    getEncoderCapabilities: () =>
      invoke<HardwareEncoderCapabilities>("get_encoder_capabilities"),
    startAudioMonitor: () => invoke<void>("start_audio_monitor"),
    stopAudioMonitor: () => invoke<void>("stop_audio_monitor"),
    startRecording: () => invoke<string>("start_recording"),
    pauseRecording: () => invoke<void>("pause_recording"),
    resumeRecording: () => invoke<void>("resume_recording"),
    stopRecording: () => invoke<EncodingSummary>("stop_recording"),
    takeScreenshot: () => invoke<ScreenshotResult>("take_screenshot"),
    pickOutputFolder: () => invoke<string | null>("pick_output_folder"),
    revealInFolder: (filePath) =>
      invoke<void>("reveal_in_folder", { filePath: filePath ?? null }),
    openAreaSelector: () => invoke<void>("open_area_selector"),
    completeAreaSelection: (region, startImmediately) =>
      invoke<AppConfig>("complete_area_selection", {
        region,
        startImmediately: startImmediately ?? false,
      }),
    cancelAreaSelection: () => invoke<void>("cancel_area_selection"),
    setCompactMode: (compact) => invoke<void>("set_compact_mode", { compact }),
    listRecordings: () => invoke<RecordingFileInfo[]>("list_recordings"),
    trimRecording: (inputPath, startSeconds, endSeconds) =>
      invoke<RecordingFileInfo>("trim_recording_file", {
        inputPath,
        startSeconds,
        endSeconds,
      }),
    deleteRecording: (filePath) =>
      invoke<void>("delete_recording_file", { filePath }),
    getHotkeys: () => invoke<GlobalHotkeyBindings>("get_hotkeys"),
    updateHotkeys: (bindings) =>
      invoke<GlobalHotkeyBindings>("update_hotkeys", { bindings }),
    resolveMediaUrl: (filePath) => convertFileSrc(filePath),
    subscribeCoreEvents: async (listener) => {
      const unlisten = await listen<CoreEvent>("lumaq://core-event", (event) => {
        listener(event.payload);
      });
      return unlisten;
    },
    subscribeHotkeys: async (listener) => {
      const unlisten = await listen<string>("lumaq://hotkey", (event) => {
        listener(event.payload);
      });
      return unlisten;
    },
    subscribeAudioLevels: async (listener) => {
      const unlisten = await listen<AudioLevelPayload>(
        "lumaq://audio-levels",
        (event) => {
          listener(event.payload);
        },
      );
      return unlisten;
    },
    subscribeAreaSelected: async (listener) => {
      const unlisten = await listen<AreaSelectionPayload>(
        "lumaq://area-selected",
        (event) => {
          listener(event.payload);
        },
      );
      return unlisten;
    },
    subscribeScreenshotSaved: async (listener) => {
      const unlisten = await listen<ScreenshotResult>(
        "lumaq://screenshot-saved",
        (event) => {
          listener(event.payload);
        },
      );
      return unlisten;
    },
    subscribeTrayActions: async (listener) => {
      const unlisten = await listen<string>("lumaq://tray-action", (event) => {
        listener(event.payload);
      });
      return unlisten;
    },
  };
}

export interface PreviewBridgeOptions {
  ffmpegInstalled?: boolean;
  initialRecordings?: RecordingFileInfo[];
  persistToStorage?: boolean;
}

function loadStoredJson<T>(key: string, fallback: T): T {
  try {
    if (typeof window === "undefined" || !window.localStorage) {
      return fallback;
    }
    const raw = window.localStorage.getItem(key);
    if (!raw) {
      return fallback;
    }
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

function saveStoredJson(key: string, value: unknown): void {
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.setItem(key, JSON.stringify(value));
    }
  } catch {
    return;
  }
}

export function createPreviewBridge(
  options: PreviewBridgeOptions = {},
): LumaqBridge {
  const persist = options.persistToStorage ?? false;
  let config = persist
    ? loadStoredJson(PREVIEW_CONFIG_STORAGE_KEY, createDefaultConfig())
    : createDefaultConfig();
  let state: RecordingState = { status: "idle" };
  let stats: RecordingStats = {
    elapsedSeconds: 0,
    framesCaptured: 0,
    framesDropped: 0,
    currentFps: 0,
    fileSizeBytes: 0,
    micDb: -60,
    systemDb: -60,
    diskFreeMb: 128_400,
  };
  let hotkeys: GlobalHotkeyBindings = persist
    ? loadStoredJson(PREVIEW_HOTKEYS_STORAGE_KEY, {
        toggleRecord: "Ctrl+Shift+R",
        togglePause: "Ctrl+Shift+P",
        toggleWebcam: "Ctrl+Shift+C",
        takeScreenshot: "Ctrl+Shift+S",
      })
    : {
        toggleRecord: "Ctrl+Shift+R",
        togglePause: "Ctrl+Shift+P",
        toggleWebcam: "Ctrl+Shift+C",
        takeScreenshot: "Ctrl+Shift+S",
      };

  let recordings: RecordingFileInfo[] = options.initialRecordings ?? [
    {
      name: "Lumaq_Demo_Walkthrough.mp4",
      path: "./recordings/Lumaq_Demo_Walkthrough.mp4",
      sizeBytes: 18_420_112,
      modifiedMs: Date.now() - 3_600_000,
      format: "mp4",
    },
    {
      name: "Lumaq_Bug_Repro.webm",
      path: "./recordings/Lumaq_Bug_Repro.webm",
      sizeBytes: 6_214_900,
      modifiedMs: Date.now() - 86_400_000,
      format: "webm",
    },
  ];

  const capabilities: HardwareEncoderCapabilities = {
    hasNvenc: false,
    hasQuicksync: true,
    hasAmf: false,
    hasVaapi: false,
    hasVideotoolbox: false,
    hasLibx264: options.ffmpegInstalled ?? true,
    hasVp9: options.ffmpegInstalled ?? true,
    ffmpegInstalled: options.ffmpegInstalled ?? true,
    ffmpegPath:
      (options.ffmpegInstalled ?? true) ? "/usr/local/bin/ffmpeg" : null,
  };

  const listeners = new Set<(event: CoreEvent) => void>();
  const audioListeners = new Set<(levels: AudioLevelPayload) => void>();
  const areaListeners = new Set<(payload: AreaSelectionPayload) => void>();
  const screenshotListeners = new Set<(result: ScreenshotResult) => void>();
  const trayListeners = new Set<(action: string) => void>();
  let ticker: ReturnType<typeof setInterval> | null = null;
  let monitorTicker: ReturnType<typeof setInterval> | null = null;
  let folderPickCount = 0;

  const emit = (event: CoreEvent) => {
    for (const fn of listeners) {
      fn(event);
    }
  };

  const stopTicker = () => {
    if (ticker !== null) {
      clearInterval(ticker);
      ticker = null;
    }
  };

  const stopMonitorTicker = () => {
    if (monitorTicker !== null) {
      clearInterval(monitorTicker);
      monitorTicker = null;
    }
  };

  return {
    isDesktop: false,
    getAreaOverlayContext: async () => ({
      monitorIndex: config.target.monitorIndex,
      monitorWidth: 2560,
      monitorHeight: 1440,
      backdropPath: null,
      initialRegion: config.target.region,
    }),
    getConfig: async () => structuredClone(config),
    updateConfig: async (next) => {
      config = structuredClone(next);
      if (persist) {
        saveStoredJson(PREVIEW_CONFIG_STORAGE_KEY, config);
      }
      return structuredClone(config);
    },
    getState: async () => state,
    getStats: async () => ({ ...stats }),
    getMonitors: async () => [
      {
        id: 0,
        name: 'Display 1 (Studio 27")',
        x: 0,
        y: 0,
        width: 2560,
        height: 1440,
        isPrimary: true,
        scaleFactor: 1.5,
      },
      {
        id: 1,
        name: "Display 2 (Reference 1080p)",
        x: 2560,
        y: 0,
        width: 1920,
        height: 1080,
        isPrimary: false,
        scaleFactor: 1,
      },
    ],
    getWindows: async () => [
      {
        id: "1042:Code",
        title: "lumaq - Visual Studio Code",
        appName: "Code",
        x: 80,
        y: 60,
        width: 1440,
        height: 900,
        isMinimized: false,
      },
      {
        id: "2091:Browser",
        title: "Design Review - Browser",
        appName: "Browser",
        x: 200,
        y: 120,
        width: 1280,
        height: 800,
        isMinimized: false,
      },
    ],
    getInputDevices: async () => [
      {
        id: "Studio USB Microphone",
        name: "Studio USB Microphone",
        isDefault: true,
        channels: 2,
        defaultSampleRate: 48_000,
      },
      {
        id: "Built-in Array Mic",
        name: "Built-in Array Mic",
        isDefault: false,
        channels: 1,
        defaultSampleRate: 48_000,
      },
    ],
    getOutputDevices: async () => [
      {
        id: "Speakers (WASAPI)",
        name: "Speakers (WASAPI)",
        isDefault: true,
        channels: 2,
        defaultSampleRate: 48_000,
      },
      {
        id: "Studio Headphones",
        name: "Studio Headphones",
        isDefault: false,
        channels: 2,
        defaultSampleRate: 48_000,
      },
    ],
    getSystemAudioCapability: async () => ({
      supported: true,
      backend: "WASAPI Loopback",
      reason: null,
    }),
    getEncoderCapabilities: async () => ({ ...capabilities }),
    startAudioMonitor: async () => {
      stopMonitorTicker();
      monitorTicker = setInterval(() => {
        if (state.status === "recording" || state.status === "paused") {
          return;
        }
        const now = Date.now();
        const micDb = config.audio.micEnabled
          ? -30 + Math.sin(now / 210) * 11 * config.audio.micVolume
          : -60;
        const systemDb = config.audio.systemAudioEnabled
          ? -34 + Math.cos(now / 290) * 9 * config.audio.systemVolume
          : -60;
        const payload: AudioLevelPayload = {
          micDb: Math.max(-60, Math.min(0, micDb)),
          systemDb: Math.max(-60, Math.min(0, systemDb)),
        };
        for (const fn of audioListeners) {
          fn(payload);
        }
      }, 240);
    },
    stopAudioMonitor: async () => {
      stopMonitorTicker();
    },
    startRecording: async () => {
      if (config.output.format !== "gif" && !capabilities.ffmpegInstalled) {
        throw new Error("ffmpeg executable not found on PATH");
      }
      const stamp = new Date()
        .toISOString()
        .replace(/[-:T]/g, "")
        .slice(0, 14);
      const filename = `${config.output.filenamePrefix}_${stamp}.${config.output.format}`;
      const outputPath = `${config.output.outputDir}/${filename}`;
      state = {
        status: "recording",
        started_at: new Date().toISOString(),
        output_path: outputPath,
        paused_duration_ms: 0,
      };
      stats = {
        elapsedSeconds: 0,
        framesCaptured: 0,
        framesDropped: 0,
        currentFps: config.video.fps,
        fileSizeBytes: 65_536,
        micDb: config.audio.micEnabled ? -18 : -60,
        systemDb: config.audio.systemAudioEnabled ? -22 : -60,
        diskFreeMb: 128_400,
      };
      emit({ type: "stateChanged", payload: state });
      emit({ type: "statsUpdated", payload: stats });

      stopTicker();
      ticker = setInterval(() => {
        if (state.status !== "recording") {
          return;
        }
        stats = {
          ...stats,
          elapsedSeconds: stats.elapsedSeconds + 0.25,
          framesCaptured:
            stats.framesCaptured + Math.round(config.video.fps * 0.25),
          currentFps: config.video.fps,
          fileSizeBytes: stats.fileSizeBytes + 142_000,
          micDb: config.audio.micEnabled
            ? -24 + Math.sin(Date.now() / 180) * 10
            : -60,
          systemDb: config.audio.systemAudioEnabled
            ? -28 + Math.cos(Date.now() / 240) * 8
            : -60,
        };
        emit({ type: "statsUpdated", payload: stats });
      }, 250);

      return outputPath;
    },
    pauseRecording: async () => {
      if (state.status !== "recording") {
        return;
      }
      state = {
        status: "paused",
        started_at: state.started_at,
        paused_at: new Date().toISOString(),
        output_path: state.output_path,
        paused_duration_ms: state.paused_duration_ms,
      };
      stats = { ...stats, micDb: -60, systemDb: -60 };
      emit({ type: "stateChanged", payload: state });
      emit({ type: "statsUpdated", payload: stats });
    },
    resumeRecording: async () => {
      if (state.status !== "paused") {
        return;
      }
      state = {
        status: "recording",
        started_at: state.started_at,
        output_path: state.output_path,
        paused_duration_ms: state.paused_duration_ms,
      };
      emit({ type: "stateChanged", payload: state });
    },
    stopRecording: async () => {
      stopTicker();
      const outputPath =
        state.status === "recording" || state.status === "paused"
          ? state.output_path
          : `${config.output.outputDir}/Lumaq_Recording.${config.output.format}`;
      const name = outputPath.split("/").pop() ?? "Lumaq_Recording.mp4";
      const finalBytes = Math.max(stats.fileSizeBytes, 248_900);
      const entry: RecordingFileInfo = {
        name,
        path: outputPath,
        sizeBytes: finalBytes,
        modifiedMs: Date.now(),
        format: config.output.format,
      };
      recordings = [entry, ...recordings];
      state = {
        status: "completed",
        output_path: outputPath,
        duration_seconds: stats.elapsedSeconds,
        file_size_bytes: finalBytes,
      };
      emit({ type: "stateChanged", payload: state });
      return {
        outputPath,
        framesWritten: Math.max(stats.framesCaptured, 15),
        bytesWritten: finalBytes,
        hasAudio: config.audio.micEnabled || config.audio.systemAudioEnabled,
      };
    },
    takeScreenshot: async () => {
      const stamp = new Date()
        .toISOString()
        .replace(/[-:T]/g, "")
        .slice(0, 14);
      const path = `${config.output.outputDir}/${config.output.filenamePrefix}_shot_${stamp}.png`;
      const result: ScreenshotResult = { path, copiedToClipboard: true };
      for (const fn of screenshotListeners) {
        fn(result);
      }
      return result;
    },
    pickOutputFolder: async () => {
      const candidates = [
        "./recordings/Demos",
        "./recordings/Captures",
        "./recordings",
      ];
      const nextDir =
        candidates[folderPickCount % candidates.length] ?? "./recordings";
      folderPickCount += 1;
      config = {
        ...config,
        output: { ...config.output, outputDir: nextDir },
      };
      if (persist) {
        saveStoredJson(PREVIEW_CONFIG_STORAGE_KEY, config);
      }
      return nextDir;
    },
    revealInFolder: async () => {},
    openAreaSelector: async () => {},
    completeAreaSelection: async (region, startImmediately) => {
      config = {
        ...config,
        target: {
          ...config.target,
          mode: "area",
          region: { ...region },
        },
      };
      if (persist) {
        saveStoredJson(PREVIEW_CONFIG_STORAGE_KEY, config);
      }
      const cloned = structuredClone(config);
      for (const fn of areaListeners) {
        fn({
          config: cloned,
          startImmediately: startImmediately ?? false,
        });
      }
      return cloned;
    },
    cancelAreaSelection: async () => {},
    setCompactMode: async () => {},
    listRecordings: async () => [...recordings],
    trimRecording: async (inputPath, startSeconds, endSeconds) => {
      if (endSeconds <= startSeconds || startSeconds < 0) {
        throw new Error("End time must be greater than start time.");
      }
      const existing = recordings.find((item) => item.path === inputPath);
      const baseName = existing?.name ?? "recording.mp4";
      const dotIndex = baseName.lastIndexOf(".");
      const stem = dotIndex > 0 ? baseName.slice(0, dotIndex) : baseName;
      const ext = existing?.format ?? "mp4";
      const trimmedName = `${stem}_trim.${ext}`;
      const trimmed: RecordingFileInfo = {
        name: trimmedName,
        path: `${config.output.outputDir}/${trimmedName}`,
        sizeBytes: Math.max(
          64_000,
          Math.round((existing?.sizeBytes ?? 180_000) * 0.5),
        ),
        modifiedMs: Date.now(),
        format: ext,
      };
      recordings = [trimmed, ...recordings];
      return trimmed;
    },
    deleteRecording: async (filePath) => {
      recordings = recordings.filter((item) => item.path !== filePath);
    },
    getHotkeys: async () => ({ ...hotkeys }),
    updateHotkeys: async (bindings) => {
      const values = Object.values(bindings).map((value) => value.trim());
      if (values.some((value) => !value.includes("+"))) {
        throw new Error("Each hotkey must include a modifier and a key.");
      }
      if (new Set(values.map((v) => v.toLowerCase())).size !== values.length) {
        throw new Error("Hotkey bindings must be unique.");
      }
      hotkeys = { ...bindings };
      if (persist) {
        saveStoredJson(PREVIEW_HOTKEYS_STORAGE_KEY, hotkeys);
      }
      return { ...hotkeys };
    },
    resolveMediaUrl: () => null,
    subscribeCoreEvents: async (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    subscribeHotkeys: async () => () => {},
    subscribeAudioLevels: async (listener) => {
      audioListeners.add(listener);
      return () => {
        audioListeners.delete(listener);
      };
    },
    subscribeAreaSelected: async (listener) => {
      areaListeners.add(listener);
      return () => {
        areaListeners.delete(listener);
      };
    },
    subscribeScreenshotSaved: async (listener) => {
      screenshotListeners.add(listener);
      return () => {
        screenshotListeners.delete(listener);
      };
    },
    subscribeTrayActions: async (listener) => {
      trayListeners.add(listener);
      return () => {
        trayListeners.delete(listener);
      };
    },
  };
}

export function createDefaultBridge(): LumaqBridge {
  return isTauriRuntime()
    ? createTauriBridge()
    : createPreviewBridge({ persistToStorage: true });
}
