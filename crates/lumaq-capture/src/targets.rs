use serde::{Deserialize, Serialize};
use tracing::error;
use xcap::{Monitor, Window};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
    pub scale_factor: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub id: String,
    pub title: String,
    pub app_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_minimized: bool,
}

#[must_use]
pub fn format_window_id(id: u32, app_name: &str) -> String {
    format!("{id}:{app_name}")
}

#[must_use]
pub fn window_id_matches(actual_id: u32, actual_app_name: &str, requested_id: &str) -> bool {
    if format_window_id(actual_id, actual_app_name) == requested_id {
        return true;
    }

    requested_id
        .split(':')
        .next()
        .and_then(|prefix| prefix.parse::<u32>().ok())
        .is_some_and(|parsed_id| parsed_id == actual_id)
}

#[must_use]
pub fn list_monitors() -> Vec<MonitorInfo> {
    match Monitor::all() {
        Ok(monitors) => monitors
            .into_iter()
            .enumerate()
            .filter_map(|(idx, monitor)| monitor_to_info(idx, &monitor))
            .collect(),
        Err(err) => {
            error!("Failed to enumerate monitors: {err}");
            vec![MonitorInfo {
                id: 0,
                name: "Primary Display".to_string(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
                scale_factor: 1.0,
            }]
        }
    }
}

fn monitor_to_info(id: usize, monitor: &Monitor) -> Option<MonitorInfo> {
    let name = monitor.name().ok()?;
    let x = monitor.x().unwrap_or(0);
    let y = monitor.y().unwrap_or(0);
    let width = monitor.width().ok()?;
    let height = monitor.height().ok()?;
    let is_primary = monitor.is_primary().unwrap_or(false);
    let scale_factor = monitor.scale_factor().unwrap_or(1.0);

    Some(MonitorInfo {
        id,
        name,
        x,
        y,
        width,
        height,
        is_primary,
        scale_factor,
    })
}

#[must_use]
pub fn list_windows() -> Vec<WindowInfo> {
    match Window::all() {
        Ok(windows) => windows
            .into_iter()
            .filter_map(|window| window_to_info(&window))
            .collect(),
        Err(err) => {
            error!("Failed to enumerate windows: {err}");
            Vec::new()
        }
    }
}

fn window_to_info(window: &Window) -> Option<WindowInfo> {
    let id = window.id().ok()?;
    let title = window.title().unwrap_or_default();
    let app_name = window.app_name().unwrap_or_default();
    let width = window.width().ok()?;
    let height = window.height().ok()?;
    let is_minimized = window.is_minimized().unwrap_or(false);

    if title.trim().is_empty() && app_name.trim().is_empty() {
        return None;
    }
    if width < 50 || height < 50 {
        return None;
    }

    let resolved_title = if title.is_empty() {
        app_name.clone()
    } else {
        title
    };

    Some(WindowInfo {
        id: format_window_id(id, &app_name),
        title: resolved_title,
        app_name,
        x: window.x().unwrap_or(0),
        y: window.y().unwrap_or(0),
        width,
        height,
        is_minimized,
    })
}

#[cfg(test)]
mod tests {
    use super::{format_window_id, window_id_matches};

    #[test]
    fn matches_formatted_and_numeric_window_ids() {
        let formatted = format_window_id(4210, "Code");
        assert_eq!(formatted, "4210:Code");
        assert!(window_id_matches(4210, "Code", &formatted));
        assert!(window_id_matches(4210, "RenamedApp", &formatted));
        assert!(window_id_matches(4210, "Code", "4210"));
        assert!(!window_id_matches(4211, "Code", &formatted));
        assert!(!window_id_matches(4210, "Code", "not-an-id"));
    }
}
