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
import { Input } from "@ui-sdk/react/input";
import { CpuIcon, KeyboardIcon, XIcon } from "lucide-react";
import { useState } from "react";
import type {
  GlobalHotkeyBindings,
  HardwareEncoderCapabilities,
} from "../types/lumaq";

interface ShortcutsDialogProps {
  hotkeys: GlobalHotkeyBindings;
  capabilities: HardwareEncoderCapabilities;
  onSaveHotkeys: (bindings: GlobalHotkeyBindings) => Promise<void>;
  onReprobeEncoders: () => Promise<void>;
}

export function ShortcutsDialog({
  hotkeys,
  capabilities,
  onSaveHotkeys,
  onReprobeEncoders,
}: ShortcutsDialogProps) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<GlobalHotkeyBindings>(hotkeys);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const handleOpenChange = (nextOpen: boolean) => {
    if (nextOpen) {
      setDraft(hotkeys);
      setError(null);
    }
    setOpen(nextOpen);
  };

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await onSaveHotkeys(draft);
      setOpen(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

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
        aria-label="Shortcuts & Encoders"
        className="!h-8 !px-2.5 inline-flex items-center gap-1.5 text-xs"
      >
        <KeyboardIcon className="w-3.5 h-3.5" aria-hidden="true" />
        <span className="hidden sm:inline">Shortcuts</span>
      </DialogTrigger>
      <DialogBackdrop />
      <DialogContent>
        <div className="flex items-start justify-between gap-3 mb-4">
          <div>
            <DialogTitle className="text-base font-semibold">
              Global Shortcuts & Hardware Encoders
            </DialogTitle>
            <DialogDescription className="text-xs text-[var(--text-secondary)] mt-1">
              Customize global hotkeys and inspect live FFmpeg encoder probing.
            </DialogDescription>
          </div>
          <DialogClose aria-label="Close shortcuts dialog">
            <XIcon className="w-4 h-4" aria-hidden="true" />
          </DialogClose>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              Toggle recording hotkey
            </FieldLabel>
            <Input
              value={draft.toggleRecord}
              onValueChange={(value) =>
                setDraft({ ...draft, toggleRecord: value })
              }
            />
          </Field>

          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              Toggle pause hotkey
            </FieldLabel>
            <Input
              value={draft.togglePause}
              onValueChange={(value) =>
                setDraft({ ...draft, togglePause: value })
              }
            />
          </Field>

          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              Toggle webcam hotkey
            </FieldLabel>
            <Input
              value={draft.toggleWebcam}
              onValueChange={(value) =>
                setDraft({ ...draft, toggleWebcam: value })
              }
            />
          </Field>

          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              Take screenshot hotkey
            </FieldLabel>
            <Input
              value={draft.takeScreenshot}
              onValueChange={(value) =>
                setDraft({ ...draft, takeScreenshot: value })
              }
            />
          </Field>
        </div>

        {error && (
          <p className="text-xs text-[var(--accent-record)] mt-2">{error}</p>
        )}

        <div className="mt-5 pt-4 border-t border-[var(--surface-border)]">
          <div className="flex items-center justify-between mb-2.5">
            <div className="flex items-center gap-1.5 text-xs font-semibold">
              <CpuIcon className="w-3.5 h-3.5" aria-hidden="true" />
              Probed FFmpeg Encoders
            </div>
            <Button
              onClick={() => void onReprobeEncoders()}
              className="text-xs"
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
        </div>

        <div className="flex justify-end gap-2 mt-5">
          <DialogClose>Close settings</DialogClose>
          <Button
            disabled={saving}
            onClick={() => void handleSave()}
            data-variant="solid"
          >
            {saving ? "Saving..." : "Save shortcuts"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
