import { Button } from "@ui-sdk/react/button";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/react/tabs";
import {
  Toast,
  ToastAction,
  ToastClose,
  ToastDescription,
  ToastRegion,
  ToastTitle,
  createToaster,
} from "@ui-sdk/react/toast";
import {
  AlertTriangleIcon,
  CameraIcon,
  CircleDotIcon,
  FilmIcon,
  HardDriveIcon,
  Minimize2Icon,
  MoonIcon,
  SlidersHorizontalIcon,
  SunIcon,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AreaSelectorOverlay } from "./components/AreaSelectorOverlay";
import { AudioMixerPanel } from "./components/AudioMixerPanel";
import { LibraryPanel } from "./components/LibraryPanel";
import { LumaqLogo } from "./components/LumaqLogo";
import { MiniRecorderBar } from "./components/MiniRecorderBar";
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
  AreaRegion,
  AudioDeviceInfo,
  AudioLevelPayload,
  GlobalHotkeyBindings,
  HardwareEncoderCapabilities,
  MonitorInfo,
  RecordingFileInfo,
  RecordingState,
  RecordingStats,
  ScreenshotResult,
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
  const [compactMode, setCompactMode] = useState(false);
  const [previewAreaOverlayOpen, setPreviewAreaOverlayOpen] = useState(false);
  const [config, setConfig] = useState<AppConfig>(createDefaultConfig);
  const [state, setState] = useState<RecordingState>({ status: "idle" });
  const [stats, setStats] = useState<RecordingStats>(DEFAULT_STATS);
  const [idleLevels, setIdleLevels] = useState<AudioLevelPayload>({
    micDb: -60,
    systemDb: -60,
  });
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
        void bridge.startAudioMonitor().catch(() => {});
      },
    );
    return () => {
      cancelled = true;
      void bridge.stopAudioMonitor().catch(() => {});
    };
  }, [bridge]);

  const showScreenshotToast = useCallback(
    (result: ScreenshotResult) => {
      const fileName = result.path.split(/[\\/]/).pop() ?? "screenshot.png";
      toaster("Screenshot saved", {
        description: result.copiedToClipboard
          ? `${fileName} copied to clipboard`
          : fileName,
        action: {
          label: "Open Folder",
          onAction: () => {
            void bridge.revealInFolder(result.path).catch(() => {});
          },
        },
      });
    },
    [bridge, toaster],
  );

  const handleTakeScreenshot = useCallback(async () => {
    setBannerError(null);
    try {
      const result = await bridge.takeScreenshot();
      if (!bridge.isDesktop) {
        showScreenshotToast(result);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setBannerError(msg);
      toaster("Unable to capture screenshot", { description: msg });
    }
  }, [bridge, showScreenshotToast, toaster]);

  const handleToggleCompactMode = useCallback(
    (next: boolean) => {
      setCompactMode(next);
      void bridge.setCompactMode(next).catch(() => {});
    },
    [bridge],
  );

  const handleOpenAreaSelector = useCallback(() => {
    if (bridge.isDesktop) {
      void bridge.openAreaSelector().catch((err) => {
        setBannerError(err instanceof Error ? err.message : String(err));
      });
      return;
    }
    setPreviewAreaOverlayOpen(true);
  }, [bridge]);

  const handleCompletePreviewArea = useCallback(
    async (region: AreaRegion) => {
      setPreviewAreaOverlayOpen(false);
      try {
        const updated = await bridge.completeAreaSelection(region);
        setConfig(updated);
        toaster("Capture area updated", {
          description: `${region.width} x ${region.height} at (${region.x}, ${region.y})`,
        });
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    },
    [bridge, toaster],
  );

  const startCaptureNow = useCallback(async () => {
    setBannerError(null);
    try {
      await bridge.updateConfig(config);
      await bridge.startRecording();
      toaster("Recording started", {
        description: `${config.output.format.toUpperCase()} at ${config.video.fps} FPS`,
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
        action: {
          label: "Open Folder",
          onAction: () => {
            void bridge.revealInFolder(summary.outputPath).catch(() => {});
          },
        },
        cancel: {
          label: "View in Library",
          onCancel: () => {
            setCompactMode(false);
            void bridge.setCompactMode(false).catch(() => {});
            setActiveTab("library");
          },
        },
      });
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge, toaster]);

  useEffect(() => {
    let unlistenEvents: (() => void) | null = null;
    let unlistenKeys: (() => void) | null = null;
    let unlistenLevels: (() => void) | null = null;
    let unlistenArea: (() => void) | null = null;
    let unlistenScreenshot: (() => void) | null = null;
    let unlistenTray: (() => void) | null = null;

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
      .subscribeAudioLevels((levels) => {
        setIdleLevels(levels);
      })
      .then((fn) => {
        unlistenLevels = fn;
      });

    void bridge
      .subscribeAreaSelected((updatedConfig) => {
        setConfig(updatedConfig);
        if (updatedConfig.target.region) {
          const r = updatedConfig.target.region;
          toaster("Capture area updated", {
            description: `${r.width} x ${r.height} at (${r.x}, ${r.y})`,
          });
        }
      })
      .then((fn) => {
        unlistenArea = fn;
      });

    void bridge
      .subscribeScreenshotSaved((result) => {
        if (bridge.isDesktop) {
          showScreenshotToast(result);
        }
      })
      .then((fn) => {
        unlistenScreenshot = fn;
      });

    void bridge
      .subscribeTrayActions((action) => {
        if (action === "toggleMiniMode") {
          setCompactMode((prev) => {
            const next = !prev;
            void bridge.setCompactMode(next).catch(() => {});
            return next;
          });
        }
      })
      .then((fn) => {
        unlistenTray = fn;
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
        } else if (action === "takeScreenshot") {
          void handleTakeScreenshot();
        }
      })
      .then((fn) => {
        unlistenKeys = fn;
      });

    return () => {
      unlistenEvents?.();
      unlistenKeys?.();
      unlistenLevels?.();
      unlistenArea?.();
      unlistenScreenshot?.();
      unlistenTray?.();
    };
  }, [
    bridge,
    handlePause,
    handleResume,
    handleStartRequest,
    handleStop,
    handleTakeScreenshot,
    showScreenshotToast,
    state.status,
    toaster,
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

  const handlePickOutputFolder = useCallback(async () => {
    try {
      const selected = await bridge.pickOutputFolder();
      if (!selected) {
        return;
      }
      setConfig((prev) => ({
        ...prev,
        output: { ...prev.output, outputDir: selected },
      }));
      const updatedClips = await bridge.listRecordings();
      setRecordings(updatedClips);
      toaster("Output folder updated", { description: selected });
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge, toaster]);

  const handleRevealInFolder = useCallback(
    async (filePath?: string) => {
      try {
        await bridge.revealInFolder(filePath ?? null);
        if (!bridge.isDesktop) {
          toaster("Opened recordings folder", {
            description: filePath ?? config.output.outputDir,
          });
        }
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    },
    [bridge, config.output.outputDir, toaster],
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

  const activeMonitor = monitors[config.target.monitorIndex] ?? monitors[0];
  const displayMicDb =
    state.status === "recording" || state.status === "paused"
      ? stats.micDb
      : idleLevels.micDb;
  const displaySystemDb =
    state.status === "recording" || state.status === "paused"
      ? stats.systemDb
      : idleLevels.systemDb;

  const toastRegion = (
    <ToastRegion toaster={toaster} data-agent-hidden>
      {(item) => (
        <Toast className="studio-card px-4 py-3 shadow-xl flex items-center gap-3">
          <div data-slot="stack" className="min-w-0 flex-1">
            <ToastTitle className="text-xs font-semibold" />
            <ToastDescription className="text-xs text-[var(--text-secondary)]" />
          </div>
          {(item.action || item.cancel) && (
            <div className="flex items-center gap-1.5 shrink-0">
              {item.cancel && (
                <ToastClose
                  action={item.cancel.onCancel}
                  className="!h-7 !px-2 text-xs"
                >
                  {item.cancel.label}
                </ToastClose>
              )}
              {item.action && (
                <ToastAction
                  data-variant="solid"
                  className="!h-7 !px-2.5 text-xs"
                />
              )}
            </div>
          )}
        </Toast>
      )}
    </ToastRegion>
  );

  const areaOverlay = previewAreaOverlayOpen ? (
    <AreaSelectorOverlay
      monitorWidth={activeMonitor?.width ?? 1920}
      monitorHeight={activeMonitor?.height ?? 1080}
      initialRegion={
        config.target.region ?? { x: 120, y: 80, width: 1280, height: 720 }
      }
      onConfirm={(region) => void handleCompletePreviewArea(region)}
      onCancel={() => setPreviewAreaOverlayOpen(false)}
    />
  ) : null;

  if (compactMode) {
    return (
      <>
        <MiniRecorderBar
          state={state}
          stats={stats}
          recordDisabled={prefixInvalid || ffmpegMissingForFormat}
          onStart={handleStartRequest}
          onPause={() => void handlePause()}
          onResume={() => void handleResume()}
          onStop={() => void handleStop()}
          onScreenshot={() => void handleTakeScreenshot()}
          onSelectArea={handleOpenAreaSelector}
          onExpandStudio={() => handleToggleCompactMode(false)}
        />
        {countdownRemaining !== null && (
          <RecordingHud
            state={state}
            stats={stats}
            countdownRemaining={countdownRemaining}
            onCancelCountdown={cancelCountdown}
            onPause={() => void handlePause()}
            onResume={() => void handleResume()}
            onStop={() => void handleStop()}
          />
        )}
        {areaOverlay}
        {toastRegion}
      </>
    );
  }

  return (
    <Tabs
      value={activeTab}
      onValueChange={(value) => {
        if (value) {
          setActiveTab(value);
        }
      }}
      className="min-h-screen flex flex-col"
    >
      <header
        data-tauri-drag-region
        className="sticky top-0 z-20 border-b border-[var(--surface-border)] bg-[var(--surface-panel)]/95 backdrop-blur-xs"
      >
        <div className="max-w-5xl mx-auto px-4 h-13 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <LumaqLogo
              size={26}
              status={
                state.status === "recording"
                  ? "recording"
                  : state.status === "paused"
                    ? "paused"
                    : "idle"
              }
            />
            <h1 className="text-sm font-semibold tracking-tight">Lumaq</h1>
          </div>

          <TabsList aria-label="Workspace sections">
            <TabsTab value="studio">
              <SlidersHorizontalIcon
                className="w-3.5 h-3.5"
                aria-hidden="true"
              />
              Record
            </TabsTab>
            <TabsTab value="library">
              <FilmIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Library ({recordings.length})
            </TabsTab>
          </TabsList>

          <div className="flex items-center gap-1.5">
            <Button
              onClick={() => void handleTakeScreenshot()}
              aria-label="Take screenshot"
              className="!h-8 !px-2.5 inline-flex items-center gap-1.5 text-xs"
            >
              <CameraIcon className="w-3.5 h-3.5" aria-hidden="true" />
              <span className="hidden sm:inline">Screenshot</span>
            </Button>

            <Button
              onClick={() => handleToggleCompactMode(true)}
              aria-label="Switch to mini mode"
              className="!h-8 !w-8 !p-0 inline-flex items-center justify-center"
            >
              <Minimize2Icon className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>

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
              className="!h-8 !w-8 !p-0 inline-flex items-center justify-center"
            >
              {theme === "dark" ? (
                <SunIcon className="w-3.5 h-3.5" aria-hidden="true" />
              ) : (
                <MoonIcon className="w-3.5 h-3.5" aria-hidden="true" />
              )}
            </Button>
          </div>
        </div>
      </header>

      <main className="flex-1 w-full max-w-5xl mx-auto px-4 py-5 flex flex-col gap-4 pb-24">
        {!capabilities.ffmpegInstalled && (
          <div
            role="alert"
            className="max-w-[780px] mx-auto w-full studio-card px-4 py-3 border-[var(--accent-warn)] flex flex-wrap items-center justify-between gap-3"
          >
            <div className="flex items-center gap-2.5">
              <AlertTriangleIcon
                className="w-4 h-4 text-[var(--accent-warn)] shrink-0"
                aria-hidden="true"
              />
              <div>
                <p className="text-xs font-semibold">
                  FFmpeg not found on system PATH
                </p>
                <p className="text-[11px] text-[var(--text-secondary)]">
                  Install FFmpeg for MP4, MKV, and WebM. GIF works without
                  FFmpeg.
                </p>
              </div>
            </div>
            <Button
              onClick={async () => {
                const nextCaps = await bridge.getEncoderCapabilities();
                setCapabilities(nextCaps);
              }}
              className="!h-7 !px-2.5 text-xs"
            >
              Check FFmpeg again
            </Button>
          </div>
        )}

        {bannerError && (
          <div
            role="alert"
            className="max-w-[780px] mx-auto w-full studio-card px-4 py-2.5 border-[var(--accent-record)] flex items-center justify-between gap-3 text-xs"
          >
            <span className="text-[var(--accent-record)] font-medium">
              {bannerError}
            </span>
            <Button
              onClick={() => setBannerError(null)}
              className="!h-7 !px-2.5 text-xs"
            >
              Dismiss error
            </Button>
          </div>
        )}

        <TabsPanel value="studio">
          <div className="max-w-[780px] mx-auto w-full studio-card overflow-hidden">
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
              onOpenAreaSelector={handleOpenAreaSelector}
            />

            <AudioMixerPanel
              audio={config.audio}
              inputDevices={inputDevices}
              outputDevices={outputDevices}
              systemCapability={systemCapability}
              micDb={displayMicDb}
              systemDb={displaySystemDb}
              disabled={isActiveRecording}
              onAudioChange={(audio) =>
                handleConfigChange({ ...config, audio })
              }
            />

            <OutputPanel
              config={config}
              capabilities={capabilities}
              disabled={isActiveRecording}
              onConfigChange={handleConfigChange}
              onPickOutputFolder={() => void handlePickOutputFolder()}
              onRevealOutputFolder={() => void handleRevealInFolder()}
            />

            <div className="studio-divider px-4 py-3 bg-[var(--surface-elevated)]/55 flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 text-[11px] text-[var(--text-secondary)] tabular-nums">
                <span>
                  {config.output.format.toUpperCase()} {config.video.fps} FPS
                </span>
                <span aria-hidden="true">|</span>
                <span className="inline-flex items-center gap-1">
                  <HardDriveIcon className="w-3 h-3" aria-hidden="true" />
                  {stats.diskFreeMb > 0
                    ? `${Math.round(stats.diskFreeMb / 1024)} GB free`
                    : "Ready"}
                </span>
                <span aria-hidden="true">|</span>
                <span>{hotkeys.toggleRecord}</span>
              </div>

              {!isActiveRecording && (
                <Button
                  className="record-cta inline-flex items-center gap-2 text-xs"
                  disabled={prefixInvalid || ffmpegMissingForFormat}
                  onClick={handleStartRequest}
                >
                  <CircleDotIcon className="w-4 h-4" aria-hidden="true" />
                  Start Recording
                </Button>
              )}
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
            onRevealInFolder={(filePath) =>
              void handleRevealInFolder(filePath)
            }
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
                action: {
                  label: "Open Folder",
                  onAction: () => {
                    void bridge.revealInFolder(trimmed.path).catch(() => {});
                  },
                },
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

      {areaOverlay}
      {toastRegion}
    </Tabs>
  );
}
