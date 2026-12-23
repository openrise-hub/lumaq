use crate::config::AppConfig;
use crate::error::CoreResult;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use tracing::warn;

#[derive(Debug, Clone)]
pub struct ConfigStore {
    base_dir: PathBuf,
}

impl ConfigStore {
    #[must_use]
    pub fn default_location() -> Self {
        let base_dir = directories::ProjectDirs::from("org", "openrise", "lumaq").map_or_else(
            || PathBuf::from("./.lumaq"),
            |dirs| dirs.config_dir().to_path_buf(),
        );
        Self { base_dir }
    }

    #[must_use]
    pub const fn with_dir(base_dir: PathBuf) -> Self {
        Self { base_dir }
    }

    #[must_use]
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    #[must_use]
    pub fn config_path(&self) -> PathBuf {
        self.base_dir.join("config.json")
    }

    #[must_use]
    pub fn load_config(&self) -> AppConfig {
        let path = self.config_path();
        let Ok(contents) = std::fs::read_to_string(&path) else {
            return AppConfig::default();
        };
        let Ok(config) = serde_json::from_str::<AppConfig>(&contents) else {
            warn!("Failed to parse persisted config at {path:?}; using defaults");
            return AppConfig::default();
        };
        Self::validated_or_default(config, &path)
    }

    fn validated_or_default(config: AppConfig, path: &Path) -> AppConfig {
        match config.validate() {
            Ok(()) => config,
            Err(err) => {
                warn!("Persisted config at {path:?} failed validation ({err}); using defaults");
                AppConfig::default()
            }
        }
    }

    pub fn save_config(&self, config: &AppConfig) -> CoreResult<()> {
        config.validate()?;
        self.save_json("config.json", config)
    }

    #[must_use]
    pub fn load_json<T: DeserializeOwned>(&self, file_name: &str) -> Option<T> {
        let path = self.base_dir.join(file_name);
        let contents = std::fs::read_to_string(&path).ok()?;
        match serde_json::from_str::<T>(&contents) {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                warn!("Failed to parse {path:?}: {err}");
                None
            }
        }
    }

    pub fn save_json<T: Serialize>(&self, file_name: &str, value: &T) -> CoreResult<()> {
        if !self.base_dir.exists() {
            std::fs::create_dir_all(&self.base_dir)?;
        }

        let target = self.base_dir.join(file_name);
        let tmp = self.base_dir.join(format!(".{file_name}.tmp"));
        let payload = serde_json::to_vec_pretty(value)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;

        let mut file = File::create(&tmp)?;
        file.write_all(&payload)?;
        file.sync_all()?;
        drop(file);

        std::fs::rename(&tmp, &target)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::ConfigStore;
    use crate::config::{AppConfig, VideoFormat};

    #[test]
    fn persists_and_reloads_validated_config_atomically() {
        let dir = std::env::temp_dir().join("lumaq_config_store_roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ConfigStore::with_dir(dir.clone());

        assert_eq!(store.load_config(), AppConfig::default());

        let mut config = AppConfig::default();
        config.video.fps = 30;
        config.output.format = VideoFormat::Webm;
        config.output.filename_prefix = "Studio_Demo".to_string();
        store.save_config(&config).unwrap();

        let reloaded = store.load_config();
        assert_eq!(reloaded.video.fps, 30);
        assert_eq!(reloaded.output.format, VideoFormat::Webm);
        assert_eq!(reloaded.output.filename_prefix, "Studio_Demo");

        config.video.fps = 120;
        store.save_config(&config).unwrap();
        assert_eq!(store.load_config().video.fps, 120);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn falls_back_to_default_on_corrupted_or_invalid_file() {
        let dir = std::env::temp_dir().join("lumaq_config_store_corrupt");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = ConfigStore::with_dir(dir.clone());
        std::fs::write(store.config_path(), "{ not valid json").unwrap();

        assert_eq!(store.load_config(), AppConfig::default());

        let mut invalid = AppConfig::default();
        invalid.video.fps = 0;
        assert!(store.save_config(&invalid).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
