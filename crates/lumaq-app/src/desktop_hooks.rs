use crossbeam_channel::{bounded, Receiver, Sender};
use egui::Context;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use lumaq_overlay::GlobalHotkeyBindings;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tracing::warn;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const TRAY_ICON_PNG: &[u8] = include_bytes!("../../../src-tauri/icons/64x64.png");
const ACTION_CHANNEL_CAPACITY: usize = 32;
const POLL_SLEEP: Duration = Duration::from_millis(25);

const MENU_TOGGLE_RECORD: &str = "lumaq_toggle_record";
const MENU_TOGGLE_PAUSE: &str = "lumaq_toggle_pause";
const MENU_SCREENSHOT: &str = "lumaq_screenshot";
const MENU_SELECT_AREA: &str = "lumaq_select_area";
const MENU_TOGGLE_MINI: &str = "lumaq_toggle_mini";
const MENU_SHOW_WINDOW: &str = "lumaq_show_window";
const MENU_QUIT: &str = "lumaq_quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopAction {
    ToggleRecord,
    TogglePause,
    TakeScreenshot,
    SelectArea,
    ToggleMini,
    ShowWindow,
    Quit,
}

fn log_hook_warn(msg: &str) {
    warn!("{msg}");
}

pub struct DesktopHooks {
    tray: Option<TrayIcon>,
    hotkey_manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    hotkey_actions: Arc<Mutex<HashMap<u32, DesktopAction>>>,
    action_rx: Receiver<DesktopAction>,
    running: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for DesktopHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesktopHooks")
            .field("has_tray", &self.tray.is_some())
            .field("has_hotkeys", &self.hotkey_manager.is_some())
            .field("registered_count", &self.registered.len())
            .finish_non_exhaustive()
    }
}

impl DesktopHooks {
    #[must_use]
    pub fn init(ctx: &Context, bindings: &GlobalHotkeyBindings) -> Self {
        let tray = build_tray_icon();
        let hotkey_manager = GlobalHotKeyManager::new()
            .map_err(|err| log_hook_warn(&format!("Global hotkey manager skipped: {err}")))
            .ok();
        let hotkey_actions = Arc::new(Mutex::new(HashMap::new()));
        let (action_tx, action_rx) = bounded(ACTION_CHANNEL_CAPACITY);
        let running = Arc::new(AtomicBool::new(true));

        let worker = spawn_event_forwarder(
            ctx.clone(),
            Arc::clone(&running),
            Arc::clone(&hotkey_actions),
            action_tx,
        );

        let mut hooks = Self {
            tray,
            hotkey_manager,
            registered: Vec::new(),
            hotkey_actions,
            action_rx,
            running,
            worker,
        };
        if let Err(err) = hooks.reload_hotkeys(bindings) {
            log_hook_warn(&format!(
                "Initial global hotkey registration skipped: {err}"
            ));
        }
        hooks
    }

    pub fn reload_hotkeys(&mut self, bindings: &GlobalHotkeyBindings) -> Result<(), String> {
        let Some(manager) = self.hotkey_manager.as_ref() else {
            return Ok(());
        };
        if !self.registered.is_empty() {
            let _ = manager.unregister_all(&self.registered);
            self.registered.clear();
        }
        let mut map = self.hotkey_actions.lock();
        map.clear();

        let entries = [
            (bindings.toggle_record.as_str(), DesktopAction::ToggleRecord),
            (bindings.toggle_pause.as_str(), DesktopAction::TogglePause),
            (
                bindings.take_screenshot.as_str(),
                DesktopAction::TakeScreenshot,
            ),
        ];

        for (raw, action) in entries {
            let hotkey = parse_hotkey_string(raw)?;
            manager
                .register(hotkey)
                .map_err(|err| format!("failed to register '{raw}': {err}"))?;
            map.insert(hotkey.id(), action);
            self.registered.push(hotkey);
        }
        drop(map);
        Ok(())
    }

    #[must_use]
    pub fn drain_actions(&self) -> Vec<DesktopAction> {
        let mut out = Vec::new();
        while let Ok(action) = self.action_rx.try_recv() {
            out.push(action);
        }
        out
    }
}

impl Drop for DesktopHooks {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(manager) = self.hotkey_manager.as_ref() {
            if !self.registered.is_empty() {
                let _ = manager.unregister_all(&self.registered);
            }
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn spawn_event_forwarder(
    ctx: Context,
    running: Arc<AtomicBool>,
    hotkey_actions: Arc<Mutex<HashMap<u32, DesktopAction>>>,
    tx: Sender<DesktopAction>,
) -> Option<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("lumaq-desktop-hooks".into())
        .spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let tray_rx = TrayIconEvent::receiver();
            let hotkey_rx = GlobalHotKeyEvent::receiver();

            while running.load(Ordering::Relaxed) {
                let mut woke = false;
                while let Ok(event) = menu_rx.try_recv() {
                    if let Some(action) = menu_id_to_action(event.id().as_ref()) {
                        let _ = tx.try_send(action);
                        woke = true;
                    }
                }
                while let Ok(event) = tray_rx.try_recv() {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        let _ = tx.try_send(DesktopAction::ShowWindow);
                        woke = true;
                    }
                }
                while let Ok(event) = hotkey_rx.try_recv() {
                    if event.state == HotKeyState::Pressed {
                        let matched = hotkey_actions.lock().get(&event.id).copied();
                        if let Some(action) = matched {
                            let _ = tx.try_send(action);
                            woke = true;
                        }
                    }
                }
                if woke {
                    ctx.request_repaint();
                }
                std::thread::sleep(POLL_SLEEP);
            }
        })
        .ok()
}

fn build_tray_icon() -> Option<TrayIcon> {
    let menu = Menu::new();
    let toggle_record = MenuItem::with_id(MENU_TOGGLE_RECORD, "Start / Stop Recording", true, None);
    let toggle_pause = MenuItem::with_id(MENU_TOGGLE_PAUSE, "Pause / Resume", true, None);
    let screenshot = MenuItem::with_id(MENU_SCREENSHOT, "Take Screenshot", true, None);
    let select_area = MenuItem::with_id(MENU_SELECT_AREA, "Select Screen Area", true, None);
    let toggle_mini = MenuItem::with_id(MENU_TOGGLE_MINI, "Toggle Mini Mode", true, None);
    let show_window = MenuItem::with_id(MENU_SHOW_WINDOW, "Show Lumaq", true, None);
    let quit = MenuItem::with_id(MENU_QUIT, "Quit", true, None);
    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();

    if let Err(err) = menu.append_items(&[
        &toggle_record,
        &toggle_pause,
        &screenshot,
        &select_area,
        &sep1,
        &toggle_mini,
        &show_window,
        &sep2,
        &quit,
    ]) {
        log_hook_warn(&format!("Tray menu build skipped: {err}"));
        return None;
    }

    let mut builder = TrayIconBuilder::new()
        .with_tooltip("Lumaq")
        .with_menu(Box::new(menu));
    if let Some(icon) = load_tray_icon() {
        builder = builder.with_icon(icon);
    }
    match builder.build() {
        Ok(tray) => Some(tray),
        Err(err) => {
            log_hook_warn(&format!("Tray icon init skipped: {err}"));
            None
        }
    }
}

fn load_tray_icon() -> Option<Icon> {
    let decoded = image::load_from_memory(TRAY_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = decoded.dimensions();
    Icon::from_rgba(decoded.into_raw(), width, height).ok()
}

fn menu_id_to_action(id: &str) -> Option<DesktopAction> {
    match id {
        MENU_TOGGLE_RECORD => Some(DesktopAction::ToggleRecord),
        MENU_TOGGLE_PAUSE => Some(DesktopAction::TogglePause),
        MENU_SCREENSHOT => Some(DesktopAction::TakeScreenshot),
        MENU_SELECT_AREA => Some(DesktopAction::SelectArea),
        MENU_TOGGLE_MINI => Some(DesktopAction::ToggleMini),
        MENU_SHOW_WINDOW => Some(DesktopAction::ShowWindow),
        MENU_QUIT => Some(DesktopAction::Quit),
        _ => None,
    }
}

pub fn parse_hotkey_string(input: &str) -> Result<HotKey, String> {
    let trimmed = input.trim();
    let parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
    if parts.len() < 2 {
        return Err(format!("hotkey must include a modifier and key: {input}"));
    }
    let Some((raw_key, raw_mods)) = parts.split_last() else {
        return Err(format!("invalid hotkey: {input}"));
    };

    let mut modifiers = Modifiers::empty();
    for raw_mod in raw_mods {
        modifiers |= parse_modifier(raw_mod)?;
    }
    let code = parse_key_code(raw_key)?;
    Ok(HotKey::new(Some(modifiers), code))
}

fn parse_modifier(token: &str) -> Result<Modifiers, String> {
    match token.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Ok(Modifiers::CONTROL),
        "shift" => Ok(Modifiers::SHIFT),
        "alt" | "option" => Ok(Modifiers::ALT),
        "cmd" | "command" | "super" | "meta" => Ok(Modifiers::META),
        "cmdorctrl" | "commandorcontrol" => {
            if cfg!(target_os = "macos") {
                Ok(Modifiers::META)
            } else {
                Ok(Modifiers::CONTROL)
            }
        }
        other => Err(format!("unknown modifier '{other}'")),
    }
}

fn parse_key_code(token: &str) -> Result<Code, String> {
    let lower = token.to_ascii_lowercase();
    if let Some(code) = parse_letter_or_digit(&lower) {
        return Ok(code);
    }
    if let Some(code) = parse_function_key(&lower) {
        return Ok(code);
    }
    parse_named_key(&lower).ok_or_else(|| format!("unknown key '{token}'"))
}

fn parse_letter_or_digit(lower: &str) -> Option<Code> {
    let ch = lower.chars().next().filter(|_| lower.len() == 1)?;
    match ch {
        'a' => Some(Code::KeyA),
        'b' => Some(Code::KeyB),
        'c' => Some(Code::KeyC),
        'd' => Some(Code::KeyD),
        'e' => Some(Code::KeyE),
        'f' => Some(Code::KeyF),
        'g' => Some(Code::KeyG),
        'h' => Some(Code::KeyH),
        'i' => Some(Code::KeyI),
        'j' => Some(Code::KeyJ),
        'k' => Some(Code::KeyK),
        'l' => Some(Code::KeyL),
        'm' => Some(Code::KeyM),
        'n' => Some(Code::KeyN),
        'o' => Some(Code::KeyO),
        'p' => Some(Code::KeyP),
        'q' => Some(Code::KeyQ),
        'r' => Some(Code::KeyR),
        's' => Some(Code::KeyS),
        't' => Some(Code::KeyT),
        'u' => Some(Code::KeyU),
        'v' => Some(Code::KeyV),
        'w' => Some(Code::KeyW),
        'x' => Some(Code::KeyX),
        'y' => Some(Code::KeyY),
        'z' => Some(Code::KeyZ),
        '0' => Some(Code::Digit0),
        '1' => Some(Code::Digit1),
        '2' => Some(Code::Digit2),
        '3' => Some(Code::Digit3),
        '4' => Some(Code::Digit4),
        '5' => Some(Code::Digit5),
        '6' => Some(Code::Digit6),
        '7' => Some(Code::Digit7),
        '8' => Some(Code::Digit8),
        '9' => Some(Code::Digit9),
        _ => None,
    }
}

fn parse_function_key(lower: &str) -> Option<Code> {
    let rest = lower.strip_prefix('f')?;
    let num = rest.parse::<u8>().ok()?;
    match num {
        1 => Some(Code::F1),
        2 => Some(Code::F2),
        3 => Some(Code::F3),
        4 => Some(Code::F4),
        5 => Some(Code::F5),
        6 => Some(Code::F6),
        7 => Some(Code::F7),
        8 => Some(Code::F8),
        9 => Some(Code::F9),
        10 => Some(Code::F10),
        11 => Some(Code::F11),
        12 => Some(Code::F12),
        _ => None,
    }
}

fn parse_named_key(lower: &str) -> Option<Code> {
    match lower {
        "space" => Some(Code::Space),
        "tab" => Some(Code::Tab),
        "enter" | "return" => Some(Code::Enter),
        "escape" | "esc" => Some(Code::Escape),
        "backspace" => Some(Code::Backspace),
        "delete" => Some(Code::Delete),
        "home" => Some(Code::Home),
        "end" => Some(Code::End),
        "pageup" => Some(Code::PageUp),
        "pagedown" => Some(Code::PageDown),
        "up" => Some(Code::ArrowUp),
        "down" => Some(Code::ArrowDown),
        "left" => Some(Code::ArrowLeft),
        "right" => Some(Code::ArrowRight),
        "printscreen" => Some(Code::PrintScreen),
        "insert" => Some(Code::Insert),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_hotkey_string;
    use global_hotkey::hotkey::{Code, Modifiers};

    #[test]
    fn parses_default_and_named_hotkeys() {
        let rec = parse_hotkey_string("Ctrl+Shift+R");
        assert!(rec.is_ok());
        if let Ok(hk) = rec {
            assert_eq!(hk.key, Code::KeyR);
            assert!(hk.mods.contains(Modifiers::CONTROL));
            assert!(hk.mods.contains(Modifiers::SHIFT));
        }

        let fn_key = parse_hotkey_string("alt + f9");
        assert!(fn_key.is_ok());
        if let Ok(hk) = fn_key {
            assert_eq!(hk.key, Code::F9);
            assert!(hk.mods.contains(Modifiers::ALT));
        }

        let named = parse_hotkey_string("Ctrl+Space");
        assert!(named.is_ok());
        if let Ok(hk) = named {
            assert_eq!(hk.key, Code::Space);
        }
    }

    #[test]
    fn rejects_invalid_hotkey_strings() {
        assert!(parse_hotkey_string("").is_err());
        assert!(parse_hotkey_string("R").is_err());
        assert!(parse_hotkey_string("Bogus+R").is_err());
        assert!(parse_hotkey_string("Ctrl+NotAKey").is_err());
    }
}
