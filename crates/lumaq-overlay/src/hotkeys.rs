use crate::error::{OverlayError, OverlayResult};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const VALID_MODIFIERS: &[&str] = &[
    "ctrl",
    "control",
    "cmd",
    "command",
    "super",
    "meta",
    "alt",
    "option",
    "shift",
    "cmdorctrl",
    "commandorcontrol",
];

const VALID_NAMED_KEYS: &[&str] = &[
    "space",
    "tab",
    "enter",
    "return",
    "escape",
    "esc",
    "backspace",
    "delete",
    "home",
    "end",
    "pageup",
    "pagedown",
    "up",
    "down",
    "left",
    "right",
    "printscreen",
    "insert",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalHotkeyBindings {
    pub toggle_record: String,
    pub toggle_pause: String,
    pub toggle_webcam: String,
    pub take_screenshot: String,
}

impl Default for GlobalHotkeyBindings {
    fn default() -> Self {
        Self {
            toggle_record: "Ctrl+Shift+R".to_string(),
            toggle_pause: "Ctrl+Shift+P".to_string(),
            toggle_webcam: "Ctrl+Shift+C".to_string(),
            take_screenshot: "Ctrl+Shift+S".to_string(),
        }
    }
}

impl GlobalHotkeyBindings {
    pub fn validate(&self) -> OverlayResult<()> {
        let bindings = [
            self.toggle_record.as_str(),
            self.toggle_pause.as_str(),
            self.toggle_webcam.as_str(),
            self.take_screenshot.as_str(),
        ];

        let mut normalized_seen = HashSet::with_capacity(bindings.len());
        for binding in bindings {
            let normalized = validate_hotkey_binding(binding)?;
            if !normalized_seen.insert(normalized) {
                return Err(OverlayError::InvalidHotkey(format!(
                    "duplicate hotkey binding: {binding}"
                )));
            }
        }

        Ok(())
    }
}

pub fn validate_hotkey_binding(binding: &str) -> OverlayResult<String> {
    let trimmed = binding.trim();
    if trimmed.is_empty() {
        return Err(OverlayError::InvalidHotkey(
            "hotkey binding must not be empty".to_string(),
        ));
    }

    let parts: Vec<&str> = trimmed.split('+').collect();
    if parts.len() < 2 {
        return Err(OverlayError::InvalidHotkey(format!(
            "hotkey must include at least one modifier and one key: {binding}"
        )));
    }

    let Some((raw_key, raw_modifiers)) = parts.split_last() else {
        return Err(OverlayError::InvalidHotkey(binding.to_string()));
    };

    let mut modifiers = Vec::with_capacity(raw_modifiers.len());
    for raw_mod in raw_modifiers {
        let token = raw_mod.trim().to_ascii_lowercase();
        if !VALID_MODIFIERS.contains(&token.as_str()) {
            return Err(OverlayError::InvalidHotkey(format!(
                "unknown modifier '{raw_mod}' in '{binding}'"
            )));
        }
        let canonical = canonical_modifier(&token);
        if modifiers.contains(&canonical) {
            return Err(OverlayError::InvalidHotkey(format!(
                "duplicate modifier '{raw_mod}' in '{binding}'"
            )));
        }
        modifiers.push(canonical);
    }

    let key = raw_key.trim().to_ascii_lowercase();
    if !is_valid_primary_key(&key) {
        return Err(OverlayError::InvalidHotkey(format!(
            "invalid primary key '{raw_key}' in '{binding}'"
        )));
    }

    modifiers.sort_unstable();
    Ok(format!("{}+{key}", modifiers.join("+")))
}

fn canonical_modifier(token: &str) -> &'static str {
    match token {
        "ctrl" | "control" => "ctrl",
        "cmd" | "command" | "super" | "meta" => "super",
        "alt" | "option" => "alt",
        "shift" => "shift",
        _ => "cmdorctrl",
    }
}

fn is_valid_primary_key(key: &str) -> bool {
    if key.len() == 1 && key.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return true;
    }

    if let Some(num) = key.strip_prefix('f') {
        if let Ok(index) = num.parse::<u8>() {
            return (1..=24).contains(&index);
        }
    }

    VALID_NAMED_KEYS.contains(&key)
}

#[cfg(test)]
mod tests {
    use super::{validate_hotkey_binding, GlobalHotkeyBindings};

    #[test]
    fn default_hotkeys_are_valid() {
        assert!(GlobalHotkeyBindings::default().validate().is_ok());
    }

    #[test]
    fn rejects_invalid_hotkey_strings() {
        for bad in [
            "",
            "R",
            "Ctrl+",
            "Ctrl++R",
            "Ctrl+Ctrl+R",
            "Control+Ctrl+R",
            "Bogus+R",
            "Ctrl+F25",
            "Ctrl+UnknownKey",
        ] {
            assert!(
                validate_hotkey_binding(bad).is_err(),
                "expected invalid hotkey: {bad}"
            );
        }
    }

    #[test]
    fn accepts_function_and_named_keys() {
        assert!(validate_hotkey_binding("CmdOrCtrl+Shift+F9").is_ok());
        assert!(validate_hotkey_binding("Alt+Space").is_ok());
    }

    #[test]
    fn rejects_duplicate_bindings_regardless_of_modifier_order() {
        let bindings = GlobalHotkeyBindings {
            toggle_pause: "Shift+Control+r".to_string(),
            ..GlobalHotkeyBindings::default()
        };
        assert!(bindings.validate().is_err());
    }
}
