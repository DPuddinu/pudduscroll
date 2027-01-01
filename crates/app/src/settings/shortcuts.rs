use eframe::egui::{Key, KeyboardShortcut, Modifiers};

#[must_use]
pub fn normalize_shortcut(shortcut: KeyboardShortcut) -> KeyboardShortcut {
    let modifiers = shortcut.modifiers;
    let modifiers = if modifiers.command || modifiers.mac_cmd {
        Modifiers {
            alt: modifiers.alt,
            ctrl: false,
            shift: modifiers.shift,
            mac_cmd: false,
            command: true,
        }
    } else {
        Modifiers {
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            mac_cmd: false,
            command: false,
        }
    };
    KeyboardShortcut::new(modifiers, shortcut.logical_key)
}

#[must_use]
pub fn shortcut_rank(shortcut: KeyboardShortcut) -> u8 {
    let modifiers = shortcut.modifiers;
    u8::from(modifiers.command)
        + u8::from(modifiers.ctrl)
        + u8::from(modifiers.alt)
        + u8::from(modifiers.shift)
        + u8::from(modifiers.mac_cmd)
}

#[must_use]
pub fn redo_alias() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Y)
}

pub(super) fn encode_shortcut(shortcut: KeyboardShortcut) -> String {
    let shortcut = normalize_shortcut(shortcut);
    let mut parts = Vec::new();
    if shortcut.modifiers.command {
        parts.push("command");
    }
    if shortcut.modifiers.ctrl {
        parts.push("ctrl");
    }
    if shortcut.modifiers.alt {
        parts.push("alt");
    }
    if shortcut.modifiers.shift {
        parts.push("shift");
    }
    parts.push(shortcut.logical_key.name());
    parts.join("+")
}

pub(super) fn parse_shortcut(text: &str) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut key = None;
    for part in text.split('+') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part {
            "command" => modifiers.command = true,
            "ctrl" => modifiers.ctrl = true,
            "alt" => modifiers.alt = true,
            "shift" => modifiers.shift = true,
            "mac" => modifiers.mac_cmd = true,
            other => key = Key::from_name(other),
        }
    }
    key.map(|key| normalize_shortcut(KeyboardShortcut::new(modifiers, key)))
}
