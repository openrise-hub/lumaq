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
    <section className="studio-divider p-4 flex flex-col gap-3">
      <div className="grid grid-cols-1 md:grid-cols-12 items-center gap-3">
        <div className="md:col-span-3 flex items-center justify-between md:justify-start gap-2.5">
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
          <span className="inline-flex items-center gap-1.5 text-xs font-medium">
            <MicIcon
              className="w-3.5 h-3.5 text-[var(--text-secondary)]"
              aria-hidden="true"
            />
            Microphone
          </span>
        </div>

        <div className="md:col-span-4">
          <Field>
            <FieldLabel className="sr-only">Microphone device</FieldLabel>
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
        </div>

        <div className="md:col-span-3 flex items-center gap-2">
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
          <span className="text-[11px] tabular-nums text-[var(--text-secondary)] w-9 text-right shrink-0">
            {Math.round(audio.micVolume * 100)}%
          </span>
        </div>

        <div className="md:col-span-2">
          <Meter value={micPercent} min={0} max={100}>
            <MeterLabel className="sr-only">Microphone level</MeterLabel>
            <div className="flex items-center gap-2">
              <MeterTrack className="flex-1">
                <MeterIndicator />
              </MeterTrack>
              <span className="text-[10px] tabular-nums text-[var(--text-secondary)] w-9 text-right shrink-0">
                {formatDb(audio.micEnabled ? micDb : -60)}
              </span>
            </div>
          </Meter>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-12 items-center gap-3">
        <div className="md:col-span-3 flex items-center justify-between md:justify-start gap-2.5">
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
          <span className="inline-flex items-center gap-1.5 text-xs font-medium">
            <Volume2Icon
              className="w-3.5 h-3.5 text-[var(--text-secondary)]"
              aria-hidden="true"
            />
            System Audio
          </span>
        </div>

        <div className="md:col-span-4">
          <Field>
            <FieldLabel className="sr-only">System audio device</FieldLabel>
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
        </div>

        <div className="md:col-span-3 flex items-center gap-2">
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
          <span className="text-[11px] tabular-nums text-[var(--text-secondary)] w-9 text-right shrink-0">
            {Math.round(audio.systemVolume * 100)}%
          </span>
        </div>

        <div className="md:col-span-2">
          <Meter value={sysPercent} min={0} max={100}>
            <MeterLabel className="sr-only">System audio level</MeterLabel>
            <div className="flex items-center gap-2">
              <MeterTrack className="flex-1">
                <MeterIndicator />
              </MeterTrack>
              <span className="text-[10px] tabular-nums text-[var(--text-secondary)] w-9 text-right shrink-0">
                {formatDb(audio.systemAudioEnabled ? systemDb : -60)}
              </span>
            </div>
          </Meter>
        </div>
      </div>

      {!systemCapability.supported && systemCapability.reason && (
        <p className="text-[11px] text-[var(--accent-warn)]">
          {systemCapability.reason}
        </p>
      )}
    </section>
  );
}
