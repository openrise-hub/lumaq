import { Button } from "@ui-sdk/react/button";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/react/tabs";
import {
  Toast,
  ToastDescription,
  ToastRegion,
  ToastTitle,
  createToaster,
} from "@ui-sdk/react/toast";
import {
  AlertTriangleIcon,
  CircleDotIcon,
  FilmIcon,
  HardDriveIcon,
  MoonIcon,
  SlidersHorizontalIcon,
  SunIcon,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AudioMixerPanel } from "./components/AudioMixerPanel";
import { LibraryPanel } from "./components/LibraryPanel";
import { OutputPanel } from "./components/OutputPanel";
import { RecordingHud } from "./components/RecordingHud";
import { ShortcutsDialog } from "./components/ShortcutsDialog";
import { SourcePanel } from "./components/SourcePanel";
import {
  createDefaultBridge,
  createDefaultConfig,
  type LumaqBridge,
} from "./lib/bridge";
import { formatBytes, validateFilenamePrefix } from "./lib/format";
import type {
  AppConfig,
  AudioDeviceInfo,
  GlobalHotkeyBindings,
  HardwareEncoderCapabilities,
  MonitorInfo,
  RecordingFileInfo,
  RecordingState,
  RecordingStats,
  SystemAudioCapability,
  WindowInfo,
} from "./types/lumaq";

interface AppProps {
  bridge?: LumaqBridge;
}

const DEFAULT_CAPABILITIES: HardwareEncoderCapabilities = {
  hasNvenc: false,
  hasQuicksync: false,
  hasAmf: false,
  hasVaapi: false,
  hasVideotoolbox: false,
  hasLibx264: false,
  hasVp9: false,
  ffmpegInstalled: false,
  ffmpegPath: null,
};

const DEFAULT_STATS: RecordingStats = {
  elapsedSeconds: 0,
  framesCaptured: 0,
  framesDropped: 0,
  currentFps: 0,
  fileSizeBytes: 0,
  micDb: -60,
  systemDb: -60,
  diskFreeMb: 0,
};

export function App({ bridge: providedBridge }: AppProps) {
  const bridge = useMemo(
    () => providedBridge ?? createDefaultBridge(),
    [providedBridge],
  );
  const [toaster] = useState(() => createToaster());

  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [activeTab, setActiveTab] = useState<string>("studio");
  const [config, setConfig] = useState<AppConfig>(createDefaultConfig);
  const [state, setState] = useState<RecordingState>({ status: "idle" });
  const [stats, setStats] = useState<RecordingStats>(DEFAULT_STATS);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [inputDevices, setInputDevices] = useState<AudioDeviceInfo[]>([]);
  const [outputDevices, setOutputDevices] = useState<AudioDeviceInfo[]>([]);
  const [systemCapability, setSystemCapability] =
    useState<SystemAudioCapability>({
      supported: true,
      backend: "System Audio",
      reason: null,
    });
  const [capabilities, setCapabilities] =
    useState<HardwareEncoderCapabilities>(DEFAULT_CAPABILITIES);
  const [recordings, setRecordings] = useState<RecordingFileInfo[]>([]);
  const [hotkeys, setHotkeys] = useState<GlobalHotkeyBindings>({
    toggleRecord: "Ctrl+Shift+R",
    togglePause: "Ctrl+Shift+P",
    toggleWebcam: "Ctrl+Shift+C",
    takeScreenshot: "Ctrl+Shift+S",
  });
  const [countdownRemaining, setCountdownRemaining] = useState<number | null>(
    null,
  );
  const [bannerError, setBannerError] = useState<string | null>(null);
  const countdownTimerRef = useRef<ReturnType<typeof setInterval> | null>(null);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  useEffect(
    () => () => {
      toaster.dismiss();
      if (countdownTimerRef.current !== null) {
        clearInterval(countdownTimerRef.current);
      }
    },
    [toaster],
  );

  useEffect(() => {
    let cancelled = false;
    void Promise.all([
      bridge.getConfig(),
      bridge.getState(),
      bridge.getStats(),
      bridge.getMonitors(),
      bridge.getWindows(),
      bridge.getInputDevices(),
      bridge.getOutputDevices(),
      bridge.getSystemAudioCapability(),
      bridge.getEncoderCapabilities(),
      bridge.listRecordings(),
      bridge.getHotkeys(),
    ]).then(
      ([
        cfg,
        currentState,
        currentStats,
        mons,
        wins,
        inputs,
        outputs,
        sysCap,
        caps,
        clips,
        keys,
      ]) => {
        if (cancelled) {
          return;
        }
        setConfig(cfg);
        setState(currentState);
        setStats(currentStats);
        setMonitors(mons);
        setWindows(wins);
        setInputDevices(inputs);
        setOutputDevices(outputs);
        setSystemCapability(sysCap);
        setCapabilities(caps);
        setRecordings(clips);
        setHotkeys(keys);
      },
    );
    return () => {
      cancelled = true;
    };
  }, [bridge]);

  const startCaptureNow = useCallback(async () => {
    setBannerError(null);
    try {
      await bridge.updateConfig(config);
      await bridge.startRecording();
      toaster("Recording started", {
        description: `Capturing ${config.output.format.toUpperCase()} at ${config.video.fps} FPS.`,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setBannerError(msg);
      toaster("Unable to start recording", { description: msg });
    }
  }, [bridge, config, toaster]);

  const cancelCountdown = useCallback(() => {
    if (countdownTimerRef.current !== null) {
      clearInterval(countdownTimerRef.current);
      countdownTimerRef.current = null;
    }
    setCountdownRemaining(null);
  }, []);

  const handleStartRequest = useCallback(() => {
    const prefixError = validateFilenamePrefix(config.output.filenamePrefix);
    if (prefixError) {
      setBannerError(prefixError);
      return;
    }

    if (config.output.format !== "gif" && !capabilities.ffmpegInstalled) {
      setBannerError(
        "FFmpeg is required for MP4, MKV, and WebM recording. Install FFmpeg or switch format to GIF.",
      );
      return;
    }

    const seconds = config.output.countdownSeconds;
    if (seconds <= 0) {
      void startCaptureNow();
      return;
    }

    cancelCountdown();
    let remaining = seconds;
    setCountdownRemaining(remaining);
    countdownTimerRef.current = setInterval(() => {
      remaining -= 1;
      if (remaining <= 0) {
        cancelCountdown();
        void startCaptureNow();
      } else {
        setCountdownRemaining(remaining);
      }
    }, 1000);
  }, [
    capabilities.ffmpegInstalled,
    cancelCountdown,
    config.output.countdownSeconds,
    config.output.filenamePrefix,
    config.output.format,
    startCaptureNow,
  ]);

  const handlePause = useCallback(async () => {
    try {
      await bridge.pauseRecording();
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge]);

  const handleResume = useCallback(async () => {
    try {
      await bridge.resumeRecording();
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge]);

  const handleStop = useCallback(async () => {
    try {
      const summary = await bridge.stopRecording();
      const updatedClips = await bridge.listRecordings();
      setRecordings(updatedClips);
      toaster("Recording saved", {
        description: `${formatBytes(summary.bytesWritten)} (${summary.framesWritten} frames)`,
      });
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge, toaster]);

  useEffect(() => {
    let unlistenEvents: (() => void) | null = null;
    let unlistenKeys: (() => void) | null = null;

    void bridge
      .subscribeCoreEvents((event) => {
        if (event.type === "stateChanged") {
          setState(event.payload);
        } else if (event.type === "statsUpdated") {
          setStats(event.payload);
        } else if (event.type === "error") {
          setBannerError(event.payload);
        }
      })
      .then((fn) => {
        unlistenEvents = fn;
      });

    void bridge
      .subscribeHotkeys((action) => {
        if (action === "toggleRecord") {
          if (state.status === "recording" || state.status === "paused") {
            void handleStop();
          } else {
            handleStartRequest();
          }
        } else if (action === "togglePause") {
          if (state.status === "recording") {
            void handlePause();
          } else if (state.status === "paused") {
            void handleResume();
          }
        }
      })
      .then((fn) => {
        unlistenKeys = fn;
      });

    return () => {
      unlistenEvents?.();
      unlistenKeys?.();
    };
  }, [
    bridge,
    handlePause,
    handleResume,
    handleStartRequest,
    handleStop,
    state.status,
  ]);

  const handleConfigChange = useCallback(
    (next: AppConfig) => {
      setConfig(next);
      setBannerError(null);
      if (!validateFilenamePrefix(next.output.filenamePrefix)) {
        void bridge.updateConfig(next).catch(() => {});
      }
    },
    [bridge],
  );

  const isActiveRecording =
    state.status === "recording" ||
    state.status === "paused" ||
    state.status === "finalizing" ||
    countdownRemaining !== null;

  const prefixInvalid = Boolean(
    validateFilenamePrefix(config.output.filenamePrefix),
  );

  const ffmpegMissingForFormat =
    !capabilities.ffmpegInstalled && config.output.format !== "gif";

  return (
    <div className="min-h-screen flex flex-col">
      <header className="sticky top-0 z-20 border-b border-[var(--surface-border)] bg-[var(--surface-panel)]/95 backdrop-blur-xs">
        <div className="max-w-7xl mx-auto px-5 h-16 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-lg bg-[var(--surface-elevated)] border border-[var(--surface-border-strong)] flex items-center justify-center">
              <span
                className="w-3.5 h-3.5 rounded-full bg-[var(--accent-record)] ring-2 ring-[var(--accent-record)]/35"
                aria-hidden="true"
              />
            </div>
            <div>
              <h1 className="text-sm font-semibold tracking-tight leading-none">
                Lumaq Studio
              </h1>
              <p className="text-[11px] text-[var(--text-secondary)] mt-1 flex items-center gap-2">
                <span>
                  {capabilities.ffmpegInstalled
                    ? "FFmpeg Ready"
                    : "FFmpeg Missing"}
                </span>
                <span aria-hidden="true">|</span>
                <span className="tabular-nums inline-flex items-center gap-1">
                  <HardDriveIcon className="w-3 h-3" aria-hidden="true" />
                  {stats.diskFreeMb > 0
                    ? `${Math.round(stats.diskFreeMb / 1024)} GB free`
                    : "Disk checked on record"}
                </span>
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2.5">
            <ShortcutsDialog
              hotkeys={hotkeys}
              capabilities={capabilities}
              onSaveHotkeys={async (next) => {
                const saved = await bridge.updateHotkeys(next);
                setHotkeys(saved);
                toaster("Shortcuts updated");
              }}
              onReprobeEncoders={async () => {
                const nextCaps = await bridge.getEncoderCapabilities();
                setCapabilities(nextCaps);
                toaster(
                  nextCaps.ffmpegInstalled
                    ? "FFmpeg detected"
                    : "FFmpeg still not found on PATH",
                );
              }}
            />

            <Button
              aria-label={
                theme === "dark"
                  ? "Switch to light theme"
                  : "Switch to dark theme"
              }
              onClick={() =>
                setTheme((current) => (current === "dark" ? "light" : "dark"))
              }
            >
              {theme === "dark" ? (
                <SunIcon className="w-4 h-4" aria-hidden="true" />
              ) : (
                <MoonIcon className="w-4 h-4" aria-hidden="true" />
              )}
            </Button>

            {!isActiveRecording && (
              <Button
                className="record-cta inline-flex items-center gap-2"
                disabled={prefixInvalid || ffmpegMissingForFormat}
                onClick={handleStartRequest}
              >
                <CircleDotIcon className="w-4 h-4" aria-hidden="true" />
                Start Recording
              </Button>
            )}
          </div>
        </div>
      </header>

      <main className="flex-1 max-w-7xl w-full mx-auto px-5 py-6 flex flex-col gap-5 pb-24">
        {!capabilities.ffmpegInstalled && (
          <div
            role="alert"
            className="studio-card p-4 border-[var(--accent-warn)] flex flex-wrap items-center justify-between gap-3"
          >
            <div className="flex items-start gap-3">
              <AlertTriangleIcon
                className="w-5 h-5 text-[var(--accent-warn)] shrink-0 mt-0.5"
                aria-hidden="true"
              />
              <div>
                <p className="text-sm font-semibold">
                  FFmpeg not found on system PATH
                </p>
                <p className="text-xs text-[var(--text-secondary)] mt-0.5">
                  Install FFmpeg (`winget install Gyan.FFmpeg`, `brew install
                  ffmpeg`, or `sudo apt install ffmpeg`) to enable MP4, MKV, and
                  WebM recording with audio muxing. GIF recording works without
                  FFmpeg.
                </p>
              </div>
            </div>
            <Button
              onClick={async () => {
                const nextCaps = await bridge.getEncoderCapabilities();
                setCapabilities(nextCaps);
              }}
            >
              Check FFmpeg again
            </Button>
          </div>
        )}

        {bannerError && (
          <div
            role="alert"
            className="studio-card p-3.5 border-[var(--accent-record)] flex items-center justify-between gap-3 text-xs"
          >
            <span className="text-[var(--accent-record)] font-medium">
              {bannerError}
            </span>
            <Button onClick={() => setBannerError(null)}>Dismiss error</Button>
          </div>
        )}

        <Tabs
          value={activeTab}
          onValueChange={(value) => {
            if (value) {
              setActiveTab(value);
            }
          }}
          className="flex flex-col gap-5"
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <TabsList aria-label="Workspace sections">
              <TabsTab value="studio">
                <SlidersHorizontalIcon
                  className="w-3.5 h-3.5"
                  aria-hidden="true"
                />
                Capture Studio
              </TabsTab>
              <TabsTab value="library">
                <FilmIcon className="w-3.5 h-3.5" aria-hidden="true" />
                Recordings Library ({recordings.length})
              </TabsTab>
            </TabsList>

            <span className="text-xs text-[var(--text-secondary)] tabular-nums">
              Record shortcut: {hotkeys.toggleRecord}
            </span>
          </div>

          <TabsPanel value="studio">
            <div className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
              <div className="lg:col-span-8 flex flex-col gap-5">
                <SourcePanel
                  target={config.target}
                  monitors={monitors}
                  windows={windows}
                  disabled={isActiveRecording}
                  onTargetChange={(target) =>
                    handleConfigChange({ ...config, target })
                  }
                  onRefreshTargets={async () => {
                    const [mons, wins] = await Promise.all([
                      bridge.getMonitors(),
                      bridge.getWindows(),
                    ]);
                    setMonitors(mons);
                    setWindows(wins);
                  }}
                />
                <AudioMixerPanel
                  audio={config.audio}
                  inputDevices={inputDevices}
                  outputDevices={outputDevices}
                  systemCapability={systemCapability}
                  micDb={stats.micDb}
                  systemDb={stats.systemDb}
                  disabled={isActiveRecording}
                  onAudioChange={(audio) =>
                    handleConfigChange({ ...config, audio })
                  }
                />
              </div>
              <div className="lg:col-span-4">
                <OutputPanel
                  config={config}
                  capabilities={capabilities}
                  disabled={isActiveRecording}
                  onConfigChange={handleConfigChange}
                />
              </div>
            </div>
          </TabsPanel>

          <TabsPanel value="library">
            <LibraryPanel
              recordings={recordings}
              ffmpegInstalled={capabilities.ffmpegInstalled}
              resolveMediaUrl={(filePath) => bridge.resolveMediaUrl(filePath)}
              onRefresh={async () => {
                const updated = await bridge.listRecordings();
                setRecordings(updated);
              }}
              onTrim={async (inputPath, start, end) => {
                const trimmed = await bridge.trimRecording(
                  inputPath,
                  start,
                  end,
                );
                const updated = await bridge.listRecordings();
                setRecordings(updated);
                toaster("Trimmed clip exported", {
                  description: trimmed.name,
                });
              }}
              onDelete={async (filePath) => {
                await bridge.deleteRecording(filePath);
                const updated = await bridge.listRecordings();
                setRecordings(updated);
                toaster("Recording deleted");
              }}
            />
          </TabsPanel>
        </Tabs>
      </main>

      <RecordingHud
        state={state}
        stats={stats}
        countdownRemaining={countdownRemaining}
        onCancelCountdown={cancelCountdown}
        onPause={() => void handlePause()}
        onResume={() => void handleResume()}
        onStop={() => void handleStop()}
      />

      <ToastRegion toaster={toaster} data-agent-hidden>
        {() => (
          <Toast className="studio-card px-4 py-3 shadow-xl">
            <div data-slot="stack">
              <ToastTitle className="text-xs font-semibold" />
              <ToastDescription className="text-xs text-[var(--text-secondary)]" />
            </div>
          </Toast>
        )}
      </ToastRegion>
    </div>
  );
}
