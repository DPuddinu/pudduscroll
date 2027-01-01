use crate::unix::{DisplayRecord, preferred_file};
use crate::windows::advanced_color_is_active;

#[test]
fn system_display_profile_is_icc_when_present() {
    let _ = crate::compositor_is_srgb(None);
    let Some(bytes) = crate::profile_bytes(None) else {
        return;
    };
    assert!(bytes.len() > 128);
    assert_eq!(&bytes[36..40], b"acsp");
}

#[test]
fn advanced_color_flags_follow_the_enabled_bits() {
    assert!(!advanced_color_is_active(0));
    assert!(!advanced_color_is_active(1));
    assert!(!advanced_color_is_active(0x5));
    assert!(advanced_color_is_active(1 << 1));
    assert!(!advanced_color_is_active(1 << 2));
    assert!(!advanced_color_is_active((1 << 1) | (1 << 3)));
}

#[test]
fn preferred_display_matches_the_output_name() {
    let records = vec![
        display(&["eDP-1", "xrandr-eDP-1"], "/icc/internal.icc"),
        display(&["xrandr-HDMI-A-1"], "/icc/external.icc"),
        DisplayRecord {
            names: vec!["eDP-10".to_string()],
            kind: "display".to_string(),
            enabled: true,
            file: Some("/icc/other.icc".to_string()),
        },
        DisplayRecord {
            names: vec!["printer".to_string()],
            kind: "printer".to_string(),
            enabled: true,
            file: Some("/icc/printer.icc".to_string()),
        },
        DisplayRecord {
            names: vec!["eDP-2".to_string()],
            kind: "display".to_string(),
            enabled: false,
            file: Some("/icc/disabled.icc".to_string()),
        },
    ];
    assert_eq!(
        preferred_file(&records, Some("HDMI-A-1")),
        Some("/icc/external.icc")
    );
    assert_eq!(
        preferred_file(&records, Some("eDP-1")),
        Some("/icc/internal.icc")
    );
    assert_eq!(
        preferred_file(&records, Some("eDP-10")),
        Some("/icc/other.icc")
    );
    assert_eq!(preferred_file(&records, None), Some("/icc/internal.icc"));
    assert_eq!(
        preferred_file(&records, Some("missing")),
        Some("/icc/internal.icc")
    );
}

fn display(names: &[&str], file: &str) -> DisplayRecord {
    DisplayRecord {
        names: names.iter().map(|name| (*name).to_string()).collect(),
        kind: "display".to_string(),
        enabled: true,
        file: Some(file.to_string()),
    }
}
