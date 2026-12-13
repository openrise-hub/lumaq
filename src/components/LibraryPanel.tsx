import {
  AlertDialog,
  AlertDialogBackdrop,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@ui-sdk/react/alert-dialog";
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
import { Field, FieldLabel } from "@ui-sdk/react/field";
import {
  NumberInput,
  NumberInputControl,
  NumberInputDecrement,
  NumberInputGroup,
  NumberInputIncrement,
} from "@ui-sdk/react/number-input";
import {
  FilmIcon,
  FolderOpenIcon,
  MinusIcon,
  PlusIcon,
  RefreshCwIcon,
  ScissorsIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react";
import { useState } from "react";
import { formatBytes, formatTimestamp } from "../lib/format";
import type { RecordingFileInfo } from "../types/lumaq";

interface LibraryPanelProps {
  recordings: RecordingFileInfo[];
  ffmpegInstalled: boolean;
  resolveMediaUrl: (path: string) => string | null;
  onRefresh: () => void;
  onRevealInFolder: (filePath?: string) => void;
  onTrim: (
    inputPath: string,
    startSeconds: number,
    endSeconds: number,
  ) => Promise<void>;
  onDelete: (filePath: string) => Promise<void>;
}

export function LibraryPanel({
  recordings,
  ffmpegInstalled,
  resolveMediaUrl,
  onRefresh,
  onRevealInFolder,
  onTrim,
  onDelete,
}: LibraryPanelProps) {
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [trimOpen, setTrimOpen] = useState(false);
  const [trimStart, setTrimStart] = useState(0);
  const [trimEnd, setTrimEnd] = useState(5);
  const [trimming, setTrimming] = useState(false);

  const selected =
    recordings.find((item) => item.path === selectedPath) ??
    recordings[0] ??
    null;

  const mediaUrl = selected ? resolveMediaUrl(selected.path) : null;

  const handleTrimSubmit = async () => {
    if (!selected) {
      return;
    }
    setTrimming(true);
    try {
      await onTrim(selected.path, trimStart, trimEnd);
      setTrimOpen(false);
    } finally {
      setTrimming(false);
    }
  };

  return (
    <section className="studio-card overflow-hidden grid grid-cols-1 lg:grid-cols-12 min-h-[460px]">
      <div className="lg:col-span-4 border-b lg:border-b-0 lg:border-r border-[var(--surface-border)] p-3.5 flex flex-col gap-3">
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-medium text-[var(--text-secondary)]">
            {recordings.length} {recordings.length === 1 ? "clip" : "clips"} in
            output directory
          </span>
          <div className="flex items-center gap-1">
            <Button
              onClick={() => onRevealInFolder()}
              aria-label="Open recordings folder"
              className="!h-7 !w-7 !p-0 inline-flex items-center justify-center"
            >
              <FolderOpenIcon className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>
            <Button
              onClick={onRefresh}
              aria-label="Refresh recordings library"
              className="!h-7 !w-7 !p-0 inline-flex items-center justify-center"
            >
              <RefreshCwIcon className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>
          </div>
        </div>

        {recordings.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center text-center gap-1.5 py-8 text-[var(--text-secondary)]">
            <FilmIcon className="w-6 h-6" aria-hidden="true" />
            <p className="text-xs font-medium text-[var(--text-primary)]">
              No recordings yet
            </p>
          </div>
        ) : (
          <div className="flex flex-col gap-1.5">
            {recordings.map((item) => {
              const active = selected?.path === item.path;
              return (
                <Button
                  key={item.path}
                  onClick={() => setSelectedPath(item.path)}
                  className={`!h-auto px-2.5 py-2 rounded-md text-left flex flex-col items-start gap-1 border ${
                    active
                      ? "!border-[var(--ui-primary)] !bg-[var(--surface-elevated)]"
                      : "!border-transparent !bg-transparent hover:!bg-[var(--surface-elevated)]/60"
                  }`}
                >
                  <div className="w-full flex items-center justify-between gap-2">
                    <span className="text-xs font-medium truncate">
                      {item.name}
                    </span>
                    <span className="text-[10px] uppercase tracking-wider px-1.5 py-0.5 rounded bg-[var(--ui-muted)] text-[var(--text-secondary)]">
                      {item.format}
                    </span>
                  </div>
                  <div className="w-full flex items-center justify-between text-[11px] text-[var(--text-secondary)] tabular-nums">
                    <span>{formatBytes(item.sizeBytes)}</span>
                    <span>{formatTimestamp(item.modifiedMs)}</span>
                  </div>
                </Button>
              );
            })}
          </div>
        )}
      </div>

      <div className="lg:col-span-8 p-4 flex flex-col gap-3">
        {selected ? (
          <>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <h2 className="text-xs font-semibold truncate">
                  {selected.name}
                </h2>
                <p className="text-[11px] text-[var(--text-secondary)] tabular-nums mt-0.5">
                  {selected.format.toUpperCase()} |{" "}
                  {formatBytes(selected.sizeBytes)} |{" "}
                  {formatTimestamp(selected.modifiedMs)}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-1.5">
                <Button
                  onClick={() => onRevealInFolder(selected.path)}
                  className="!h-7 !px-2.5 inline-flex items-center gap-1.5 text-xs"
                >
                  <FolderOpenIcon className="w-3.5 h-3.5" aria-hidden="true" />
                  Reveal in folder
                </Button>

                <Dialog open={trimOpen} onOpenChange={setTrimOpen}>
                  <DialogTrigger
                    disabled={!ffmpegInstalled || selected.format === "gif"}
                    className="!h-7 !px-2.5 inline-flex items-center gap-1.5 text-xs"
                  >
                    <ScissorsIcon className="w-3.5 h-3.5" aria-hidden="true" />
                    Trim clip
                  </DialogTrigger>
                  <DialogBackdrop />
                  <DialogContent>
                    <div className="flex items-start justify-between gap-3 mb-4">
                      <div>
                        <DialogTitle className="text-base font-semibold">
                          Trim & Export Clip
                        </DialogTitle>
                        <DialogDescription className="text-xs text-[var(--text-secondary)] mt-1">
                          Lossless FFmpeg stream-copy saved next to the original.
                        </DialogDescription>
                      </div>
                      <DialogClose aria-label="Close trim dialog">
                        <XIcon className="w-4 h-4" aria-hidden="true" />
                      </DialogClose>
                    </div>

                    <div className="grid grid-cols-2 gap-4 my-4">
                      <Field>
                        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                          Trim start (seconds)
                        </FieldLabel>
                        <NumberInput
                          value={trimStart}
                          min={0}
                          step={0.5}
                          onValueChange={(v) =>
                            setTrimStart(typeof v === "number" ? v : 0)
                          }
                        >
                          <NumberInputGroup>
                            <NumberInputDecrement aria-label="Decrease trim start">
                              <MinusIcon className="w-3 h-3" aria-hidden="true" />
                            </NumberInputDecrement>
                            <NumberInputControl />
                            <NumberInputIncrement aria-label="Increase trim start">
                              <PlusIcon className="w-3 h-3" aria-hidden="true" />
                            </NumberInputIncrement>
                          </NumberInputGroup>
                        </NumberInput>
                      </Field>

                      <Field>
                        <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
                          Trim end (seconds)
                        </FieldLabel>
                        <NumberInput
                          value={trimEnd}
                          min={0.5}
                          step={0.5}
                          onValueChange={(v) =>
                            setTrimEnd(typeof v === "number" ? v : 1)
                          }
                        >
                          <NumberInputGroup>
                            <NumberInputDecrement aria-label="Decrease trim end">
                              <MinusIcon className="w-3 h-3" aria-hidden="true" />
                            </NumberInputDecrement>
                            <NumberInputControl />
                            <NumberInputIncrement aria-label="Increase trim end">
                              <PlusIcon className="w-3 h-3" aria-hidden="true" />
                            </NumberInputIncrement>
                          </NumberInputGroup>
                        </NumberInput>
                      </Field>
                    </div>

                    <div className="flex justify-end gap-2 mt-5">
                      <DialogClose>Cancel trim</DialogClose>
                      <Button
                        disabled={trimming || trimEnd <= trimStart}
                        onClick={() => void handleTrimSubmit()}
                        data-variant="solid"
                      >
                        {trimming ? "Exporting..." : "Export trimmed clip"}
                      </Button>
                    </div>
                  </DialogContent>
                </Dialog>

                <AlertDialog onOpenChange={() => {}}>
                  <AlertDialogTrigger className="!h-7 !px-2.5 inline-flex items-center gap-1.5 text-xs !text-[var(--accent-record)]">
                    <Trash2Icon className="w-3.5 h-3.5" aria-hidden="true" />
                    Delete clip
                  </AlertDialogTrigger>
                  <AlertDialogBackdrop />
                  <AlertDialogContent>
                    <AlertDialogTitle className="text-base font-semibold">
                      Delete {selected.name}?
                    </AlertDialogTitle>
                    <AlertDialogDescription className="text-xs text-[var(--text-secondary)] mt-1.5">
                      This permanently removes the file from disk.
                    </AlertDialogDescription>
                    <div className="flex justify-end gap-2 mt-5">
                      <AlertDialogClose>Keep file</AlertDialogClose>
                      <AlertDialogClose
                        value="confirm"
                        data-variant="solid"
                        data-agent-confirm={`Permanently deletes ${selected.name} from disk`}
                        onClick={() => void onDelete(selected.path)}
                        className="!bg-[var(--accent-record)] !text-white !border-[var(--accent-record)]"
                      >
                        Remove permanently
                      </AlertDialogClose>
                    </div>
                  </AlertDialogContent>
                </AlertDialog>
              </div>
            </div>

            <div className="flex-1 rounded-lg border border-[var(--surface-border)] aspect-video w-full flex items-center justify-center overflow-hidden bg-[#08090c]">
              {mediaUrl ? (
                selected.format === "gif" ? (
                  <img
                    src={mediaUrl}
                    alt={selected.name}
                    className="max-h-full max-w-full object-contain"
                  />
                ) : (
                  <video
                    key={mediaUrl}
                    src={mediaUrl}
                    controls
                    className="w-full h-full object-contain"
                  />
                )
              ) : (
                <div className="text-center p-6 flex flex-col items-center gap-1.5 text-[var(--text-secondary)]">
                  <FilmIcon className="w-7 h-7" aria-hidden="true" />
                  <p className="text-xs font-medium text-white">
                    {selected.name}
                  </p>
                  <p className="text-[11px] max-w-xs">
                    Local video playback streams natively in the Lumaq desktop
                    app.
                  </p>
                </div>
              )}
            </div>
          </>
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center text-center gap-1.5 text-[var(--text-secondary)]">
            <FilmIcon className="w-7 h-7" aria-hidden="true" />
            <p className="text-xs font-medium text-[var(--text-primary)]">
              Select a recording
            </p>
          </div>
        )}
      </div>
    </section>
  );
}
