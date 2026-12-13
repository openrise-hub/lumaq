import { Button } from "@ui-sdk/react/button";
import { Toolbar, ToolbarButton, ToolbarSeparator } from "@ui-sdk/react/toolbar";
import { PauseIcon, PlayIcon, SquareIcon } from "lucide-react";
import { formatBytes, formatDuration } from "../lib/format";
import type { RecordingState, RecordingStats } from "../types/lumaq";

interface RecordingHudProps {
  state: RecordingState;
  stats: RecordingStats;
  countdownRemaining: number | null;
  onCancelCountdown: () => void;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
}

export function RecordingHud({
  state,
  stats,
  countdownRemaining,
  onCancelCountdown,
  onPause,
  onResume,
  onStop,
}: RecordingHudProps) {
  if (countdownRemaining !== null) {
    return (
      <div
        role="status"
        aria-live="assertive"
        className="fixed inset-0 z-40 bg-black/70 backdrop-blur-xs flex flex-col items-center justify-center gap-5"
      >
        <div className="text-xs uppercase tracking-[0.25em] text-white/80">
          Recording starts in
        </div>
        <div className="tabular-nums text-8xl font-bold text-white leading-none">
          {countdownRemaining}
        </div>
        <Button onClick={onCancelCountdown} className="!bg-white/10 !text-white !border-white/30">
          Cancel countdown
        </Button>
      </div>
    );
  }

  const isRecording = state.status === "recording";
  const isPaused = state.status === "paused";
  if (!isRecording && !isPaused) {
    return null;
  }

  return (
    <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-30">
      <Toolbar aria-label="Recording controls" className="recording-hud">
        <div className="flex items-center gap-2 pl-1">
          <span
            className={`rec-dot ${isPaused ? "rec-dot-paused" : ""}`}
            aria-hidden="true"
          />
          <span className="text-xs font-semibold uppercase tracking-wider">
            {isPaused ? "Paused" : "Live"}
          </span>
        </div>

        <ToolbarSeparator />

        <div className="flex items-center gap-4 text-xs tabular-nums">
          <span aria-label="Elapsed duration">
            {formatDuration(stats.elapsedSeconds)}
          </span>
          <span className="text-[var(--text-secondary)]">
            {Math.round(stats.currentFps)} FPS
          </span>
          <span className="text-[var(--text-secondary)]">
            {formatBytes(stats.fileSizeBytes)}
          </span>
        </div>

        <ToolbarSeparator />

        {isPaused ? (
          <ToolbarButton
            onClick={onResume}
            className="inline-flex items-center gap-1.5"
          >
            <PlayIcon className="w-3.5 h-3.5" aria-hidden="true" />
            Resume
          </ToolbarButton>
        ) : (
          <ToolbarButton
            onClick={onPause}
            className="inline-flex items-center gap-1.5"
          >
            <PauseIcon className="w-3.5 h-3.5" aria-hidden="true" />
            Pause
          </ToolbarButton>
        )}

        <ToolbarButton
          onClick={onStop}
          className="inline-flex items-center gap-1.5 !bg-[var(--accent-record)] !text-white !border-[var(--accent-record)]"
        >
          <SquareIcon className="w-3.5 h-3.5 fill-current" aria-hidden="true" />
          Stop
        </ToolbarButton>
      </Toolbar>
    </div>
  );
}
