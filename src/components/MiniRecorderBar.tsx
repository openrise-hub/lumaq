import { Button } from "@ui-sdk/react/button";
import {
  CameraIcon,
  CircleDotIcon,
  CropIcon,
  Maximize2Icon,
  PauseIcon,
  PlayIcon,
  SquareIcon,
} from "lucide-react";
import { formatDuration } from "../lib/format";
import type { RecordingState, RecordingStats } from "../types/lumaq";
import { LumaqLogo } from "./LumaqLogo";

interface MiniRecorderBarProps {
  state: RecordingState;
  stats: RecordingStats;
  recordDisabled: boolean;
  onStart: () => void;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
  onScreenshot: () => void;
  onSelectArea: () => void;
  onExpandStudio: () => void;
}

export function MiniRecorderBar({
  state,
  stats,
  recordDisabled,
  onStart,
  onPause,
  onResume,
  onStop,
  onScreenshot,
  onSelectArea,
  onExpandStudio,
}: MiniRecorderBarProps) {
  const isRecording = state.status === "recording";
  const isPaused = state.status === "paused";
  const isActive = isRecording || isPaused;

  return (
    <div
      data-tauri-drag-region
      className="min-h-screen w-full flex items-center justify-center p-2 bg-[var(--surface-canvas)]"
    >
      <div
        role="region"
        aria-label="Compact recorder controls"
        className="studio-card w-full max-w-[444px] px-3 py-2 flex items-center justify-between gap-2.5 shadow-xl"
      >
        <div className="flex items-center gap-2 min-w-0">
          <LumaqLogo
            size={20}
            compact
            status={
              isRecording ? "recording" : isPaused ? "paused" : "idle"
            }
          />
          <span className="text-xs font-semibold tabular-nums">
            {isActive ? formatDuration(stats.elapsedSeconds) : "Lumaq Ready"}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          {!isActive ? (
            <Button
              disabled={recordDisabled}
              onClick={onStart}
              className="record-cta !h-8 !px-3 text-xs inline-flex items-center gap-1.5"
            >
              <CircleDotIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Record
            </Button>
          ) : (
            <>
              {isPaused ? (
                <Button
                  onClick={onResume}
                  aria-label="Resume recording"
                  className="!h-8 !px-2.5 text-xs inline-flex items-center gap-1"
                >
                  <PlayIcon className="w-3.5 h-3.5" aria-hidden="true" />
                  Resume
                </Button>
              ) : (
                <Button
                  onClick={onPause}
                  aria-label="Pause recording"
                  className="!h-8 !px-2.5 text-xs inline-flex items-center gap-1"
                >
                  <PauseIcon className="w-3.5 h-3.5" aria-hidden="true" />
                  Pause
                </Button>
              )}
              <Button
                onClick={onStop}
                aria-label="Stop recording"
                className="record-cta !h-8 !px-2.5 text-xs inline-flex items-center gap-1"
              >
                <SquareIcon
                  className="w-3 h-3 fill-current"
                  aria-hidden="true"
                />
                Stop
              </Button>
            </>
          )}

          <Button
            onClick={onScreenshot}
            aria-label="Take screenshot"
            className="!h-8 !px-2"
          >
            <CameraIcon className="w-3.5 h-3.5" aria-hidden="true" />
          </Button>

          {!isActive && (
            <Button
              onClick={onSelectArea}
              aria-label="Select screen area"
              className="!h-8 !px-2"
            >
              <CropIcon className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>
          )}

          <Button
            onClick={onExpandStudio}
            aria-label="Expand to full studio"
            className="!h-8 !px-2"
          >
            <Maximize2Icon className="w-3.5 h-3.5" aria-hidden="true" />
          </Button>
        </div>
      </div>
    </div>
  );
}
