use crate::state::{resolve_allowed_path, RECORDING_EXTENSIONS, REVEAL_EXTENSIONS};
use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use tracing::warn;

fn log_platform_warn(msg: &str) {
    warn!("{msg}");
}

#[must_use]
pub fn pick_output_folder(current_dir: &Path) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title("Choose Recordings Folder");
    if current_dir.exists() {
        dialog = dialog.set_directory(current_dir);
    }
    dialog.pick_folder()
}

pub fn reveal_in_folder(output_dir: &Path, file_path: Option<&Path>) -> Result<(), String> {
    if let Some(candidate) = file_path {
        let target = resolve_allowed_path(output_dir, candidate, REVEAL_EXTENSIONS)?;
        return reveal_target_file(&target);
    }
    if !output_dir.exists() {
        std::fs::create_dir_all(output_dir).map_err(|err| err.to_string())?;
    }
    open::that(output_dir).map_err(|err| err.to_string())
}

pub fn open_media_file(output_dir: &Path, file_path: &Path) -> Result<(), String> {
    let target = resolve_allowed_path(output_dir, file_path, RECORDING_EXTENSIONS)?;
    open::that(target).map_err(|err| err.to_string())
}

#[must_use]
pub fn copy_png_to_clipboard(path: &Path) -> bool {
    let decoded = match image::open(path) {
        Ok(img) => img.into_rgba8(),
        Err(err) => {
            log_platform_warn(&format!("Failed to decode screenshot for clipboard: {err}"));
            return false;
        }
    };
    let (width, height) = decoded.dimensions();
    let img_data = ImageData {
        width: width as usize,
        height: height as usize,
        bytes: Cow::Owned(decoded.into_raw()),
    };
    match Clipboard::new().and_then(|mut cb| cb.set_image(img_data)) {
        Ok(()) => true,
        Err(err) => {
            log_platform_warn(&format!("Clipboard image write skipped: {err}"));
            false
        }
    }
}

#[cfg(target_os = "windows")]
fn reveal_target_file(target: &Path) -> Result<(), String> {
    let arg = format!("/select,{}", target.display());
    let _child = std::process::Command::new("explorer.exe")
        .arg(arg)
        .spawn()
        .map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn reveal_target_file(target: &Path) -> Result<(), String> {
    let _child = std::process::Command::new("open")
        .arg("-R")
        .arg(target)
        .spawn()
        .map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn reveal_target_file(target: &Path) -> Result<(), String> {
    let parent = target.parent().unwrap_or(target);
    open::that(parent).map_err(|err| err.to_string())
}
