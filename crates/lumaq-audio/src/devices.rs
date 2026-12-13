use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub channels: u16,
    pub default_sample_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemAudioCapability {
    pub supported: bool,
    pub backend: String,
    pub reason: Option<String>,
}

pub(crate) fn device_name(device: &cpal::Device) -> Option<String> {
    device
        .description()
        .ok()
        .map(|desc| desc.name().to_string())
}

#[must_use]
pub fn assign_unique_device_ids(names: &[String]) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());

    for name in names {
        let entry = counts.entry(name.as_str()).or_insert(0);
        *entry += 1;
        if *entry == 1 {
            ids.push(name.clone());
        } else {
            ids.push(format!("{name}#{entry}"));
        }
    }

    ids
}

#[must_use]
pub fn parse_device_id_selector(device_id: &str) -> (&str, usize) {
    if let Some((base, suffix)) = device_id.rsplit_once('#') {
        if let Ok(occurrence) = suffix.parse::<usize>() {
            if occurrence >= 1 {
                return (base, occurrence);
            }
        }
    }
    (device_id, 1)
}

#[must_use]
pub fn is_monitor_source_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("monitor of")
        || lower.ends_with(".monitor")
        || lower.contains("loopback")
        || lower.contains("blackhole")
}

#[must_use]
pub fn system_audio_capability() -> SystemAudioCapability {
    #[cfg(target_os = "windows")]
    {
        SystemAudioCapability {
            supported: true,
            backend: "WASAPI Loopback".to_string(),
            reason: None,
        }
    }

    #[cfg(target_os = "linux")]
    {
        let has_monitor = list_input_devices()
            .iter()
            .any(|dev| is_monitor_source_name(&dev.name));
        if has_monitor {
            SystemAudioCapability {
                supported: true,
                backend: "PipeWire / PulseAudio Monitor".to_string(),
                reason: None,
            }
        } else {
            SystemAudioCapability {
                supported: false,
                backend: "PipeWire / PulseAudio Monitor".to_string(),
                reason: Some(
                    "No monitor or loopback input source detected; enable a PulseAudio or PipeWire monitor source".to_string(),
                ),
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let has_virtual_loopback = list_input_devices()
            .iter()
            .any(|dev| is_monitor_source_name(&dev.name));
        let has_output = !list_output_devices().is_empty();
        if has_virtual_loopback || has_output {
            SystemAudioCapability {
                supported: true,
                backend: "CoreAudio Loopback / Virtual Input".to_string(),
                reason: if has_virtual_loopback {
                    None
                } else {
                    Some(
                        "Output-only CoreAudio loopback requires macOS 14.6+ or a virtual loopback input such as BlackHole".to_string(),
                    )
                },
            }
        } else {
            SystemAudioCapability {
                supported: false,
                backend: "CoreAudio Loopback".to_string(),
                reason: Some("No output or virtual loopback audio device detected".to_string()),
            }
        }
    }
}

#[must_use]
pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_device_name = host
        .default_input_device()
        .and_then(|device| device_name(&device));

    match host.input_devices() {
        Ok(devices) => {
            let mut raw = Vec::new();
            for device in devices {
                let Some(name) = device_name(&device) else {
                    continue;
                };
                let config = device.default_input_config().ok();
                let channels = config
                    .as_ref()
                    .map_or(2, cpal::SupportedStreamConfig::channels);
                let default_sample_rate = config
                    .as_ref()
                    .map_or(48_000, cpal::SupportedStreamConfig::sample_rate);
                raw.push((name, channels, default_sample_rate));
            }
            build_device_info_list(raw, default_device_name.as_deref())
        }
        Err(err) => {
            error!("Failed to enumerate input devices: {err}");
            Vec::new()
        }
    }
}

#[must_use]
pub fn list_output_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_device_name = host
        .default_output_device()
        .and_then(|device| device_name(&device));

    match host.output_devices() {
        Ok(devices) => {
            let mut raw = Vec::new();
            for device in devices {
                let Some(name) = device_name(&device) else {
                    continue;
                };
                let config = device.default_output_config().ok();
                let channels = config
                    .as_ref()
                    .map_or(2, cpal::SupportedStreamConfig::channels);
                let default_sample_rate = config
                    .as_ref()
                    .map_or(48_000, cpal::SupportedStreamConfig::sample_rate);
                raw.push((name, channels, default_sample_rate));
            }
            build_device_info_list(raw, default_device_name.as_deref())
        }
        Err(err) => {
            error!("Failed to enumerate output devices: {err}");
            Vec::new()
        }
    }
}

fn build_device_info_list(
    raw: Vec<(String, u16, u32)>,
    default_name: Option<&str>,
) -> Vec<AudioDeviceInfo> {
    let names: Vec<String> = raw.iter().map(|(name, _, _)| name.clone()).collect();
    let ids = assign_unique_device_ids(&names);
    let mut marked_default = false;

    raw.into_iter()
        .zip(ids)
        .map(|((name, channels, default_sample_rate), id)| {
            let is_default = if !marked_default && default_name == Some(name.as_str()) {
                marked_default = true;
                true
            } else {
                false
            };
            AudioDeviceInfo {
                id,
                name,
                is_default,
                channels,
                default_sample_rate,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{assign_unique_device_ids, is_monitor_source_name, parse_device_id_selector};

    #[test]
    fn disambiguates_duplicate_device_names() {
        let names = vec![
            "USB Audio".to_string(),
            "Built-in Mic".to_string(),
            "USB Audio".to_string(),
            "USB Audio".to_string(),
        ];
        let ids = assign_unique_device_ids(&names);
        assert_eq!(
            ids,
            vec!["USB Audio", "Built-in Mic", "USB Audio#2", "USB Audio#3"]
        );
    }

    #[test]
    fn parses_device_id_selector_with_occurrence() {
        assert_eq!(parse_device_id_selector("USB Audio"), ("USB Audio", 1));
        assert_eq!(parse_device_id_selector("USB Audio#2"), ("USB Audio", 2));
        assert_eq!(parse_device_id_selector("Mic #A"), ("Mic #A", 1));
    }

    #[test]
    fn detects_monitor_source_names() {
        assert!(is_monitor_source_name("Monitor of Built-in Audio"));
        assert!(is_monitor_source_name("alsa_output.pci.stereo.monitor"));
        assert!(is_monitor_source_name("BlackHole 2ch"));
        assert!(!is_monitor_source_name("Blue Yeti Stereo Microphone"));
    }
}
