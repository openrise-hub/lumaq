use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use tracing::error;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub channels: u16,
    pub default_sample_rate: u32,
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device
        .description()
        .ok()
        .map(|desc| desc.name().to_string())
}

#[must_use]
pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_device_name = host
        .default_input_device()
        .and_then(|device| device_name(&device));

    match host.input_devices() {
        Ok(devices) => devices
            .filter_map(|device| {
                let name = device_name(&device)?;
                let is_default = default_device_name.as_deref() == Some(name.as_str());
                let config = device.default_input_config().ok();
                let channels = config
                    .as_ref()
                    .map_or(2, cpal::SupportedStreamConfig::channels);
                let default_sample_rate = config
                    .as_ref()
                    .map_or(48_000, cpal::SupportedStreamConfig::sample_rate);

                Some(AudioDeviceInfo {
                    id: name.clone(),
                    name,
                    is_default,
                    channels,
                    default_sample_rate,
                })
            })
            .collect(),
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
        Ok(devices) => devices
            .filter_map(|device| {
                let name = device_name(&device)?;
                let is_default = default_device_name.as_deref() == Some(name.as_str());
                let config = device.default_output_config().ok();
                let channels = config
                    .as_ref()
                    .map_or(2, cpal::SupportedStreamConfig::channels);
                let default_sample_rate = config
                    .as_ref()
                    .map_or(48_000, cpal::SupportedStreamConfig::sample_rate);

                Some(AudioDeviceInfo {
                    id: name.clone(),
                    name,
                    is_default,
                    channels,
                    default_sample_rate,
                })
            })
            .collect(),
        Err(err) => {
            error!("Failed to enumerate output devices: {err}");
            Vec::new()
        }
    }
}
