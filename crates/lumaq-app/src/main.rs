#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::{NativeOptions, Renderer};
use egui::{IconData, ViewportBuilder};
use lumaq_app::LumaqShell;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

const APP_ICON_PNG: &[u8] = include_bytes!("../../../src-tauri/icons/128x128.png");

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let mut viewport = ViewportBuilder::default()
        .with_title("Lumaq")
        .with_inner_size([760.0, 430.0])
        .with_min_inner_size([640.0, 360.0])
        .with_resizable(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = NativeOptions {
        viewport,
        renderer: Renderer::Glow,
        ..NativeOptions::default()
    };

    eframe::run_native(
        "Lumaq",
        options,
        Box::new(|_cc| Ok(Box::new(LumaqShell::default()))),
    )
}

fn load_app_icon() -> Option<IconData> {
    let decoded = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = decoded.dimensions();
    Some(IconData {
        rgba: decoded.into_raw(),
        width,
        height,
    })
}
