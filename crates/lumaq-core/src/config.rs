use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_FILENAME_PREFIX_LEN: usize = 128;
const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    FullScreen,
    Window,
    Area,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for AreaRegion {
    fn default() -> Self {
        Self {
            x: 100,
            y: 100,
            width: 1280,
            height: 720,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetSelection {
    pub mode: CaptureMode,
    pub monitor_index: usize,
    pub window_id: Option<String>,
    pub window_title: Option<String>,
    pub region: Option<AreaRegion>,
}

impl Default for TargetSelection {
    fn default() -> Self {
        Self {
            mode: CaptureMode::FullScreen,
            monitor_index: 0,
            window_id: None,
            window_title: None,
            region: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoFormat {
    #[default]
    Mp4,
    Mkv,
    Webm,
    Gif,
}

impl VideoFormat {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Gif => "gif",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QualityPreset {
    Ultra,
    #[default]
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HardwareEncoderMode {
    #[default]
    Auto,
    Nvenc,
    QuickSync,
    Amf,
    Vaapi,
    VideoToolbox,
    SoftwareCpu,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSettings {
    pub fps: u32,
    pub show_cursor: bool,
    pub quality: QualityPreset,
    pub encoder: HardwareEncoderMode,
    pub scale_factor: f32,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            fps: 60,
            show_cursor: true,
            quality: QualityPreset::High,
            encoder: HardwareEncoderMode::Auto,
            scale_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSettings {
    pub mic_enabled: bool,
    pub mic_device_id: Option<String>,
    pub mic_volume: f32,
    pub system_audio_enabled: bool,
    pub system_device_id: Option<String>,
    pub system_volume: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            mic_enabled: true,
            mic_device_id: None,
            mic_volume: 1.0,
            system_audio_enabled: true,
            system_device_id: None,
            system_volume: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WebcamShape {
    #[default]
    Circle,
    RoundedRectangle,
    Square,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebcamPipSettings {
    pub enabled: bool,
    pub device_id: Option<String>,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub shape: WebcamShape,
    pub mirror: bool,
    pub border_color: String,
    pub border_width: u32,
}

impl Default for WebcamPipSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            device_id: None,
            width: 240,
            height: 240,
            x: 40,
            y: 40,
            shape: WebcamShape::Circle,
            mirror: true,
            border_color: "#6366F1".to_string(),
            border_width: 3,
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayEffectsSettings {
    pub show_mouse_clicks: bool,
    pub click_ripple_color: String,
    pub show_cursor_halo: bool,
    pub show_keystrokes: bool,
    pub keycast_position_bottom: bool,
    pub magnifier_enabled: bool,
    pub magnifier_scale: f32,
}

impl Default for OverlayEffectsSettings {
    fn default() -> Self {
        Self {
            show_mouse_clicks: true,
            click_ripple_color: "#38BDF8".to_string(),
            show_cursor_halo: false,
            show_keystrokes: false,
            keycast_position_bottom: true,
            magnifier_enabled: false,
            magnifier_scale: 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputSettings {
    pub output_dir: PathBuf,
    pub format: VideoFormat,
    pub filename_prefix: String,
    pub countdown_seconds: u32,
    pub auto_stop_minutes: Option<u32>,
    pub min_disk_space_mb: u64,
}

impl Default for OutputSettings {
    fn default() -> Self {
        let default_dir = directories::UserDirs::new()
            .and_then(|dirs| dirs.video_dir().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("./recordings"));

        Self {
            output_dir: default_dir,
            format: VideoFormat::Mp4,
            filename_prefix: "Lumaq_Recording".to_string(),
            countdown_seconds: 3,
            auto_stop_minutes: None,
            min_disk_space_mb: 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub target: TargetSelection,
    pub video: VideoSettings,
    pub audio: AudioSettings,
    pub webcam: WebcamPipSettings,
    pub effects: OverlayEffectsSettings,
    pub output: OutputSettings,
}

impl AppConfig {
    pub fn validate(&self) -> CoreResult<()> {
        validate_target(&self.target)?;
        validate_video(&self.video)?;
        validate_audio(&self.audio)?;
        validate_webcam(&self.webcam)?;
        validate_effects(&self.effects)?;
        validate_output(&self.output)
    }
}

fn invalid_config(field: &'static str, reason: impl Into<String>) -> CoreError {
    CoreError::InvalidConfig {
        field,
        reason: reason.into(),
    }
}

fn validate_target(target: &TargetSelection) -> CoreResult<()> {
    if target.mode == CaptureMode::Area && target.region.is_none() {
        return Err(invalid_config(
            "target.region",
            "area capture requires a region",
        ));
    }

    if let Some(ref region) = target.region {
        if region.width < 2 || region.height < 2 {
            return Err(invalid_config(
                "target.region",
                "region width and height must be at least 2 pixels",
            ));
        }
    }

    Ok(())
}

fn validate_video(video: &VideoSettings) -> CoreResult<()> {
    if !(1..=240).contains(&video.fps) {
        return Err(invalid_config("video.fps", "fps must be between 1 and 240"));
    }

    if !video.scale_factor.is_finite() || !(0.25..=2.0).contains(&video.scale_factor) {
        return Err(invalid_config(
            "video.scale_factor",
            "scale_factor must be finite and between 0.25 and 2.0",
        ));
    }

    Ok(())
}

fn validate_audio(audio: &AudioSettings) -> CoreResult<()> {
    if !audio.mic_volume.is_finite() || !(0.0..=2.0).contains(&audio.mic_volume) {
        return Err(invalid_config(
            "audio.mic_volume",
            "mic_volume must be finite and between 0.0 and 2.0",
        ));
    }

    if !audio.system_volume.is_finite() || !(0.0..=2.0).contains(&audio.system_volume) {
        return Err(invalid_config(
            "audio.system_volume",
            "system_volume must be finite and between 0.0 and 2.0",
        ));
    }

    Ok(())
}

fn validate_webcam(webcam: &WebcamPipSettings) -> CoreResult<()> {
    if !(32..=4096).contains(&webcam.width) || !(32..=4096).contains(&webcam.height) {
        return Err(invalid_config(
            "webcam.dimensions",
            "webcam width and height must be between 32 and 4096",
        ));
    }

    if !is_valid_hex_color(&webcam.border_color) {
        return Err(invalid_config(
            "webcam.border_color",
            "border_color must be a valid hex color (#RGB, #RRGGBB, or #RRGGBBAA)",
        ));
    }

    Ok(())
}

fn validate_effects(effects: &OverlayEffectsSettings) -> CoreResult<()> {
    if !effects.magnifier_scale.is_finite() || !(1.0..=8.0).contains(&effects.magnifier_scale) {
        return Err(invalid_config(
            "effects.magnifier_scale",
            "magnifier_scale must be finite and between 1.0 and 8.0",
        ));
    }

    if !is_valid_hex_color(&effects.click_ripple_color) {
        return Err(invalid_config(
            "effects.click_ripple_color",
            "click_ripple_color must be a valid hex color (#RGB, #RRGGBB, or #RRGGBBAA)",
        ));
    }

    Ok(())
}

fn validate_output(output: &OutputSettings) -> CoreResult<()> {
    if output.output_dir.as_os_str().is_empty() {
        return Err(invalid_config(
            "output.output_dir",
            "output_dir must not be empty",
        ));
    }

    let _sanitized = sanitize_filename_prefix(&output.filename_prefix)?;

    if matches!(output.auto_stop_minutes, Some(0)) {
        return Err(invalid_config(
            "output.auto_stop_minutes",
            "auto_stop_minutes must be at least 1 when set",
        ));
    }

    Ok(())
}

#[must_use]
pub fn is_valid_hex_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|ch| ch.is_ascii_hexdigit())
}

pub fn sanitize_filename_prefix(prefix: &str) -> CoreResult<String> {
    if prefix.is_empty() || prefix.trim().is_empty() {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix must not be empty",
        ));
    }

    if prefix.len() > MAX_FILENAME_PREFIX_LEN {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix exceeds 128 characters",
        ));
    }

    if prefix != prefix.trim() || prefix.ends_with('.') {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix cannot have leading/trailing whitespace or trailing dots",
        ));
    }

    if prefix.starts_with('-') {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix cannot start with '-'",
        ));
    }

    if prefix.contains("..") {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix cannot contain '..'",
        ));
    }

    if prefix.chars().any(is_forbidden_filename_char) {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix contains path separators or forbidden filename characters",
        ));
    }

    if is_reserved_windows_name(prefix) {
        return Err(invalid_config(
            "output.filename_prefix",
            "filename_prefix uses a reserved system filename",
        ));
    }

    Ok(prefix.to_string())
}

const fn is_forbidden_filename_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\0'
        )
}

fn is_reserved_windows_name(prefix: &str) -> bool {
    let stem = prefix.split('.').next().unwrap_or(prefix);
    RESERVED_WINDOWS_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

#[cfg(test)]
mod tests {
    use super::{is_valid_hex_color, sanitize_filename_prefix, AppConfig, AreaRegion, CaptureMode};

    #[test]
    fn default_config_is_valid() {
        assert!(AppConfig::default().validate().is_ok());
    }

    #[test]
    fn rejects_invalid_fps_and_scale() {
        let mut zero_fps = AppConfig::default();
        zero_fps.video.fps = 0;
        assert!(zero_fps.validate().is_err());

        let mut excessive_fps = AppConfig::default();
        excessive_fps.video.fps = 300;
        assert!(excessive_fps.validate().is_err());

        let mut nan_scale = AppConfig::default();
        nan_scale.video.scale_factor = f32::NAN;
        assert!(nan_scale.validate().is_err());

        let mut tiny_scale = AppConfig::default();
        tiny_scale.video.scale_factor = 0.1;
        assert!(tiny_scale.validate().is_err());
    }

    #[test]
    fn rejects_invalid_audio_volumes() {
        let mut negative = AppConfig::default();
        negative.audio.mic_volume = -0.1;
        assert!(negative.validate().is_err());

        let mut infinite = AppConfig::default();
        infinite.audio.system_volume = f32::INFINITY;
        assert!(infinite.validate().is_err());
    }

    #[test]
    fn validates_hex_colors() {
        assert!(is_valid_hex_color("#FFF"));
        assert!(is_valid_hex_color("#38BDF8"));
        assert!(is_valid_hex_color("#38BDF8AA"));
        assert!(!is_valid_hex_color("38BDF8"));
        assert!(!is_valid_hex_color("#ZZZZZZ"));
        assert!(!is_valid_hex_color("#12345"));
    }

    #[test]
    fn validates_area_region_requirements() {
        let mut missing_region = AppConfig::default();
        missing_region.target.mode = CaptureMode::Area;
        missing_region.target.region = None;
        assert!(missing_region.validate().is_err());

        let mut tiny_region = AppConfig::default();
        tiny_region.target.mode = CaptureMode::Area;
        tiny_region.target.region = Some(AreaRegion {
            x: 0,
            y: 0,
            width: 1,
            height: 100,
        });
        assert!(tiny_region.validate().is_err());
    }

    #[test]
    fn rejects_unsafe_filename_prefixes() {
        for bad in [
            "",
            "   ",
            "-flag",
            "../escape",
            "dir/clip",
            "dir\\clip",
            "CON",
            "nul.txt",
            "bad:name",
            "clip.",
            " lead",
            "trail ",
        ] {
            assert!(
                sanitize_filename_prefix(bad).is_err(),
                "expected err for {bad:?}"
            );
        }
        assert!(sanitize_filename_prefix("Lumaq_Recording-01").is_ok());
    }
}
