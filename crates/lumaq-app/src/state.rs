use lumaq_core::{AppConfig, QualityPreset, VideoFormat};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

pub const HOTKEYS_FILE_NAME: &str = "hotkeys.json";
pub const UI_PREFS_FILE_NAME: &str = "ui_prefs.json";
pub const RECORDING_EXTENSIONS: &[&str] = &["mp4", "mkv", "webm", "gif"];
pub const REVEAL_EXTENSIONS: &[&str] = &["mp4", "mkv", "webm", "gif", "png"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppTab {
    #[default]
    Record,
    Library,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    OutputAudio,
    Shortcuts,
    Encoders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureProfile {
    Demo,
    Share,
    Web,
    Gif,
}

impl CaptureProfile {
    pub const ALL: [Self; 4] = [Self::Demo, Self::Share, Self::Web, Self::Gif];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Demo => "Demo (MP4 60p)",
            Self::Share => "Share (MP4 30p)",
            Self::Web => "Web (WebM 30p)",
            Self::Gif => "GIF (15p)",
        }
    }

    pub const fn apply_to(self, config: &mut AppConfig) {
        match self {
            Self::Demo => {
                config.output.format = VideoFormat::Mp4;
                config.video.fps = 60;
                config.video.quality = QualityPreset::High;
            }
            Self::Share => {
                config.output.format = VideoFormat::Mp4;
                config.video.fps = 30;
                config.video.quality = QualityPreset::Medium;
            }
            Self::Web => {
                config.output.format = VideoFormat::Webm;
                config.video.fps = 30;
                config.video.quality = QualityPreset::Medium;
            }
            Self::Gif => {
                config.output.format = VideoFormat::Gif;
                config.video.fps = 15;
                config.video.quality = QualityPreset::Low;
            }
        }
    }

    #[must_use]
    pub const fn from_config(config: &AppConfig) -> Self {
        match (config.output.format, config.video.fps) {
            (VideoFormat::Gif, _) => Self::Gif,
            (VideoFormat::Webm, _) => Self::Web,
            (VideoFormat::Mp4 | VideoFormat::Mkv, fps) if fps <= 30 => Self::Share,
            (VideoFormat::Mp4 | VideoFormat::Mkv, _) => Self::Demo,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingFileInfo {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_ms: u64,
    pub format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct ToastNotice {
    pub message: String,
    pub kind: ToastKind,
    pub file_path: Option<PathBuf>,
    pub open_library: bool,
    pub created_at: Instant,
}

impl ToastNotice {
    #[must_use]
    pub fn success(
        message: impl Into<String>,
        file_path: Option<PathBuf>,
        open_library: bool,
    ) -> Self {
        Self {
            message: message.into(),
            kind: ToastKind::Success,
            file_path,
            open_library,
            created_at: Instant::now(),
        }
    }

    #[must_use]
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: ToastKind::Error,
            file_path: None,
            open_library: false,
            created_at: Instant::now(),
        }
    }

    #[must_use]
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            kind: ToastKind::Info,
            file_path: None,
            open_library: false,
            created_at: Instant::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    pub theme: ThemeMode,
}

#[must_use]
pub fn format_duration(seconds: f64) -> String {
    let clamped = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let rounded = clamped.floor().to_string();
    let total = rounded.parse::<u64>().unwrap_or(0);
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let small_bytes = u32::try_from(bytes);
    let size_f64 = if let Ok(val) = small_bytes {
        f64::from(val)
    } else {
        let kib_u64 = bytes / 1024;
        let mib_u64 = kib_u64 / 1024;
        if mib_u64 >= 1024 {
            let gib_tenths = (mib_u64 * 10) / 1024;
            return format!("{}.{} GB", gib_tenths / 10, gib_tenths % 10);
        }
        let mib_tenths = (kib_u64 * 10) / 1024;
        return format!("{}.{} MB", mib_tenths / 10, mib_tenths % 10);
    };

    if size_f64 >= GIB {
        format!("{:.1} GB", size_f64 / GIB)
    } else if size_f64 >= MIB {
        format!("{:.1} MB", size_f64 / MIB)
    } else if size_f64 >= KIB {
        format!("{:.0} KB", size_f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[must_use]
pub fn db_to_meter_unit(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn list_recordings_in_dir(output_dir: &Path) -> Vec<RecordingFileInfo> {
    if !output_dir.exists() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(output_dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if let Some(info) = recording_file_info(&entry.path()) {
            files.push(info);
        }
    }
    files.sort_by_key(|info| std::cmp::Reverse(info.modified_ms));
    files
}

#[must_use]
pub fn recording_file_info(path: &Path) -> Option<RecordingFileInfo> {
    if !path.is_file() {
        return None;
    }
    let name = path.file_name()?.to_str()?.to_string();
    if name.starts_with('.') {
        return None;
    }
    let format = path.extension()?.to_str()?.to_ascii_lowercase();
    if !RECORDING_EXTENSIONS.contains(&format.as_str()) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|dur| u64::try_from(dur.as_millis()).ok())
        .unwrap_or(0);

    Some(RecordingFileInfo {
        name,
        path: path.to_path_buf(),
        size_bytes: meta.len(),
        modified_ms,
        format,
    })
}

pub fn resolve_allowed_path(
    output_dir: &Path,
    candidate: &Path,
    allowed_extensions: &[&str],
) -> Result<PathBuf, String> {
    let canonical_dir = std::fs::canonicalize(output_dir).map_err(|err| err.to_string())?;
    let canonical_file = std::fs::canonicalize(candidate).map_err(|err| err.to_string())?;
    if !canonical_file.starts_with(&canonical_dir) {
        return Err("file path must reside inside the configured output directory".to_string());
    }
    let is_allowed = canonical_file
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            allowed_extensions.contains(&lower.as_str())
        });
    if !is_allowed {
        return Err("unsupported file extension".to_string());
    }
    Ok(canonical_file)
}

#[must_use]
pub fn display_folder_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map_or_else(|| path.display().to_string(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::{
        db_to_meter_unit, format_bytes, format_duration, resolve_allowed_path, CaptureProfile,
        ThemeMode, REVEAL_EXTENSIONS,
    };
    use lumaq_core::{AppConfig, QualityPreset, VideoFormat};

    #[test]
    fn capture_profiles_round_trip_config() {
        let mut cfg = AppConfig::default();
        CaptureProfile::Demo.apply_to(&mut cfg);
        assert_eq!(cfg.output.format, VideoFormat::Mp4);
        assert_eq!(cfg.video.fps, 60);
        assert_eq!(cfg.video.quality, QualityPreset::High);
        assert_eq!(CaptureProfile::from_config(&cfg), CaptureProfile::Demo);

        CaptureProfile::Share.apply_to(&mut cfg);
        assert_eq!(CaptureProfile::from_config(&cfg), CaptureProfile::Share);

        CaptureProfile::Web.apply_to(&mut cfg);
        assert_eq!(cfg.output.format, VideoFormat::Webm);
        assert_eq!(CaptureProfile::from_config(&cfg), CaptureProfile::Web);

        CaptureProfile::Gif.apply_to(&mut cfg);
        assert_eq!(cfg.output.format, VideoFormat::Gif);
        assert_eq!(cfg.video.fps, 15);
        assert_eq!(CaptureProfile::from_config(&cfg), CaptureProfile::Gif);
    }

    #[test]
    fn formats_duration_and_bytes() {
        assert_eq!(format_duration(-2.0), "00:00");
        assert_eq!(format_duration(65.9), "01:05");
        assert_eq!(format_duration(3661.0), "01:01:01");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(6 * 1024 * 1024 * 1024), "6.0 GB");
    }

    #[test]
    fn maps_db_levels_and_theme_toggle() {
        assert_eq!(db_to_meter_unit(-60.0), 0.0);
        assert_eq!(db_to_meter_unit(-90.0), 0.0);
        assert_eq!(db_to_meter_unit(0.0), 1.0);
        assert_eq!(db_to_meter_unit(10.0), 1.0);
        assert_eq!(db_to_meter_unit(f32::NAN), 0.0);
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggled(), ThemeMode::Dark);
    }

    #[test]
    fn allowed_path_rejects_escape_and_disallowed_extension() {
        let dir = std::env::temp_dir().join("lumaq_app_state_path_check");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());

        let valid = dir.join("clip.mp4");
        let invalid = dir.join("notes.txt");
        assert!(std::fs::write(&valid, b"mp4").is_ok());
        assert!(std::fs::write(&invalid, b"txt").is_ok());

        assert!(resolve_allowed_path(&dir, &valid, REVEAL_EXTENSIONS).is_ok());
        assert!(resolve_allowed_path(&dir, &invalid, REVEAL_EXTENSIONS).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
