import { Field, FieldLabel } from "@ui-sdk/react/field";
import {
  Meter,
  MeterIndicator,
  MeterLabel,
  MeterTrack,
} from "@ui-sdk/react/meter";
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
import { Switch, SwitchThumb } from "@ui-sdk/react/switch";
import { MicIcon, Volume2Icon } from "lucide-react";
import { dbToMeterPercent, formatDb } from "../lib/format";
import type {
  AudioDeviceInfo,
  AudioSettings,
  SystemAudioCapability,
} from "../types/lumaq";

interface AudioMixerPanelProps {
  audio: AudioSettings;
  inputDevices: AudioDeviceInfo[];
  outputDevices: AudioDeviceInfo[];
  systemCapability: SystemAudioCapability;
  micDb: number;
  systemDb: number;
  disabled: boolean;
  onAudioChange: (next: AudioSettings) => void;
}

export function AudioMixerPanel({
  audio,
  inputDevices,
  outputDevices,
  systemCapability,
  micDb,
  systemDb,
  disabled,
  onAudioChange,
}: AudioMixerPanelProps) {
  const micPercent = audio.micEnabled ? dbToMeterPercent(micDb) : 0;
  const sysPercent = audio.systemAudioEnabled ? dbToMeterPercent(systemDb) : 0;

  return (
    <section className="studio-card p-5 flex flex-col gap-5">
      <div>
        <h2 className="text-sm font-semibold tracking-tight">Audio Mixer</h2>
        <p className="text-xs text-[var(--text-secondary)] mt-0.5">
          Synchronize microphone and system loopback channels into your output.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div className="studio-subcard p-4 flex flex-col gap-3.5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <MicIcon
                className="w-4 h-4 text-[var(--text-secondary)]"
                aria-hidden="true"
              />
              <span className="text-sm font-medium">Microphone</span>
            </div>
            <Field className="!flex-row items-center gap-2">
              <FieldLabel className="sr-only">Enable microphone</FieldLabel>
              <Switch
                checked={audio.micEnabled}
                disabled={disabled}
                onCheckedChange={(checked) =>
                  onAudioChange({ ...audio, micEnabled: checked })
                }
              >
                <SwitchThumb />
              </Switch>
            </Field>
          </div>

          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              Microphone device
            </FieldLabel>
            <Select
              disabled={disabled || !audio.micEnabled}
              placeholder="Default microphone"
              value={audio.micDeviceId}
              items={inputDevices.map((dev) => ({
                value: dev.id,
                label: dev.isDefault ? `${dev.name} (Default)` : dev.name,
              }))}
              onValueChange={(value) =>
                onAudioChange({ ...audio, micDeviceId: value })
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
            <div className="flex items-center justify-between text-xs">
              <FieldLabel className="font-medium text-[var(--text-secondary)]">
                Microphone gain
              </FieldLabel>
              <span className="tabular-nums text-[var(--text-secondary)]">
                {Math.round(audio.micVolume * 100)}%
              </span>
            </div>
            <Slider
              value={Math.round(audio.micVolume * 100)}
              min={0}
              max={200}
              step={5}
              disabled={disabled || !audio.micEnabled}
              onValueChange={(val) => {
                const numeric = Array.isArray(val) ? (val[0] ?? 100) : val;
                onAudioChange({ ...audio, micVolume: numeric / 100 });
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

          <Meter value={micPercent} min={0} max={100}>
            <div className="flex items-center justify-between text-xs mb-1">
              <MeterLabel className="text-[var(--text-secondary)]">
                Microphone level
              </MeterLabel>
              <span className="tabular-nums text-[var(--text-secondary)]">
                {formatDb(audio.micEnabled ? micDb : -60)}
              </span>
            </div>
            <MeterTrack>
              <MeterIndicator />
            </MeterTrack>
          </Meter>
        </div>

        <div className="studio-subcard p-4 flex flex-col gap-3.5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Volume2Icon
                className="w-4 h-4 text-[var(--text-secondary)]"
                aria-hidden="true"
              />
              <span className="text-sm font-medium">System Audio</span>
            </div>
            <Field className="!flex-row items-center gap-2">
              <FieldLabel className="sr-only">Enable system audio</FieldLabel>
              <Switch
                checked={audio.systemAudioEnabled}
                disabled={disabled || !systemCapability.supported}
                onCheckedChange={(checked) =>
                  onAudioChange({ ...audio, systemAudioEnabled: checked })
                }
              >
                <SwitchThumb />
              </Switch>
            </Field>
          </div>

          <div className="flex items-center justify-between gap-2 text-xs">
            <span className="text-[var(--text-secondary)]">
              {systemCapability.backend}
            </span>
            <span
              className={`px-2 py-0.5 rounded-full text-[11px] font-medium ${
                systemCapability.supported
                  ? "bg-emerald-500/15 text-[var(--accent-ready)]"
                  : "bg-amber-500/15 text-[var(--accent-warn)]"
              }`}
            >
              {systemCapability.supported ? "Loopback Ready" : "Setup Needed"}
            </span>
          </div>

          {!systemCapability.supported && systemCapability.reason && (
            <p className="text-xs text-[var(--accent-warn)]">
              {systemCapability.reason}
            </p>
          )}

          <Field>
            <FieldLabel className="text-xs font-medium text-[var(--text-secondary)]">
              System audio device
            </FieldLabel>
            <Select
              disabled={
                disabled ||
                !audio.systemAudioEnabled ||
                !systemCapability.supported
              }
              placeholder="Default system output"
              value={audio.systemDeviceId}
              items={outputDevices.map((dev) => ({
                value: dev.id,
                label: dev.isDefault ? `${dev.name} (Default)` : dev.name,
              }))}
              onValueChange={(value) =>
                onAudioChange({ ...audio, systemDeviceId: value })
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

          <Field>
            <div className="flex items-center justify-between text-xs">
              <FieldLabel className="font-medium text-[var(--text-secondary)]">
                System audio gain
              </FieldLabel>
              <span className="tabular-nums text-[var(--text-secondary)]">
                {Math.round(audio.systemVolume * 100)}%
              </span>
            </div>
            <Slider
              value={Math.round(audio.systemVolume * 100)}
              min={0}
              max={200}
              step={5}
              disabled={disabled || !audio.systemAudioEnabled}
              onValueChange={(val) => {
                const numeric = Array.isArray(val) ? (val[0] ?? 100) : val;
                onAudioChange({ ...audio, systemVolume: numeric / 100 });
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

          <Meter value={sysPercent} min={0} max={100}>
            <div className="flex items-center justify-between text-xs mb-1">
              <MeterLabel className="text-[var(--text-secondary)]">
                System audio level
              </MeterLabel>
              <span className="tabular-nums text-[var(--text-secondary)]">
                {formatDb(audio.systemAudioEnabled ? systemDb : -60)}
              </span>
            </div>
            <MeterTrack>
              <MeterIndicator />
            </MeterTrack>
          </Meter>
        </div>
      </div>
    </section>
  );
}
