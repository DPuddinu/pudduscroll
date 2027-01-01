use super::*;

#[test]
fn command_order_matches_the_binding_slots() {
    assert_eq!(Command::ALL.len(), COUNT);
    for (index, command) in Command::ALL.into_iter().enumerate() {
        assert_eq!(command.index(), index);
        assert_ne!(command.id(), "");
        assert_ne!(command.label(), "");
    }
}

#[test]
fn settings_roundtrip_keeps_export_defaults_and_bindings() {
    let dir = std::env::temp_dir().join(format!("pudduscroll-settings-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&dir);
    crate::disk::create_dir_all(&dir).unwrap();
    let mut settings = AppSettings {
        quality: 70,
        format: ExportFormat::Png,
        folder: Some(dir.join("My Photos")),
        ..AppSettings::default()
    };
    let shortcut = KeyboardShortcut::new(Modifiers::ALT.plus(Modifiers::SHIFT), Key::E);
    settings.assign(Command::Export, shortcut).unwrap();
    settings.rail = [0.25, 0.75];
    let path = dir.join("settings.txt");
    settings.save_to(&path).unwrap();
    let loaded = AppSettings::load_from(&path);
    assert_eq!(loaded.quality, 70);
    assert_eq!(loaded.format, ExportFormat::Png);
    assert_eq!(loaded.folder, Some(dir.join("My Photos")));
    assert!((loaded.rail[0] - 0.25).abs() < 1e-4);
    assert!((loaded.rail[1] - 0.75).abs() < 1e-4);
    assert!(loaded.binding(Command::Export).modifiers.alt);
    assert!(loaded.binding(Command::Export).modifiers.shift);
    assert_eq!(loaded.binding(Command::Export).logical_key, Key::E);
    assert_eq!(
        loaded.binding(Command::Undo),
        AppSettings::default().binding(Command::Undo)
    );
    assert_eq!(loaded, AppSettings::parse(&loaded.encode()));
    let _ = crate::disk::remove_dir_all(&dir);
}

#[test]
fn assign_rejects_a_shortcut_another_command_uses() {
    let mut settings = AppSettings::default();
    let undo = settings.binding(Command::Undo);
    assert_eq!(settings.assign(Command::Export, undo), Err(Command::Undo));
    assert_eq!(
        settings.binding(Command::Export),
        AppSettings::default().binding(Command::Export)
    );
}

#[test]
fn captured_ctrl_stores_command() {
    let mut settings = AppSettings::default();
    let raw = KeyboardShortcut::new(
        Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        },
        Key::E,
    );
    settings.assign(Command::Export, raw).unwrap();
    let stored = settings.binding(Command::Export);
    assert!(stored.modifiers.command);
    assert!(!stored.modifiers.ctrl);
    assert_eq!(stored.logical_key, Key::E);
}

#[test]
fn broken_lines_keep_the_other_defaults() {
    let settings = AppSettings::parse(
        "\
quality nope
format gif
folder
bind paste command+q
bind export command+z
bind missing command+a
quality 40
rail nope
rail 0
",
    );
    assert_eq!(settings.quality, 40);
    assert_eq!(settings.format, ExportFormat::Jpeg);
    assert!(settings.folder.is_none());
    assert_eq!(settings.rail, DEFAULT_RAIL_WEIGHTS);
    let defaults = AppSettings::default();
    assert_eq!(
        settings.binding(Command::Paste),
        defaults.binding(Command::Paste)
    );
    assert_eq!(
        settings.binding(Command::Export),
        defaults.binding(Command::Export)
    );
}

#[test]
fn missing_file_uses_jpeg_at_ninety() {
    let path = std::env::temp_dir().join(format!(
        "pudduscroll-settings-missing-{}-{}.txt",
        std::process::id(),
        "absent"
    ));
    let _ = crate::disk::remove_file(&path);
    let settings = AppSettings::load_from(&path);
    assert_eq!(settings.quality, 90);
    assert_eq!(settings.format, ExportFormat::Jpeg);
    assert!(settings.folder.is_none());
    assert_eq!(
        settings.binding(Command::AddCanvas).logical_key,
        Key::CloseBracket
    );
}
