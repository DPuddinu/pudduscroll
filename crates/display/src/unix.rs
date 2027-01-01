pub(crate) struct DisplayRecord {
    pub(crate) names: Vec<String>,
    pub(crate) kind: String,
    pub(crate) enabled: bool,
    pub(crate) file: Option<String>,
}

fn names_output(name: &str, output: &str) -> bool {
    name == output
        || name
            .strip_prefix("xrandr-")
            .is_some_and(|rest| rest == output)
        || name
            .strip_prefix("wayland-")
            .is_some_and(|rest| rest == output)
}

pub(crate) fn preferred_file<'a>(
    records: &'a [DisplayRecord],
    output: Option<&str>,
) -> Option<&'a str> {
    let mut fallback = None;
    for record in records {
        if record.kind != "display" || !record.enabled {
            continue;
        }
        let Some(file) = record.file.as_deref() else {
            continue;
        };
        if record
            .names
            .iter()
            .any(|name| output.is_some_and(|output| names_output(name, output)))
        {
            return Some(file);
        }
        if fallback.is_none() {
            fallback = Some(file);
        }
    }
    fallback
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
pub(crate) fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    colord_profile(device).or_else(x11_profile)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn colord_profile(device: Option<&str>) -> Option<Vec<u8>> {
    let records = colord_records()?;
    let path = preferred_file(&records, device)?;
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 128 && bytes.get(36..40) == Some(b"acsp") {
        Some(bytes)
    } else {
        None
    }
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn colord_records() -> Option<Vec<DisplayRecord>> {
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedObjectPath;

    let connection = Connection::session().ok()?;
    let reply = connection
        .call_method(
            Some("org.freedesktop.ColorManager"),
            "/org/freedesktop/ColorManager",
            Some("org.freedesktop.ColorManager"),
            "GetDevices",
            &(),
        )
        .ok()?;
    let paths: Vec<OwnedObjectPath> = reply.body().deserialize().ok()?;
    let mut records = Vec::new();
    for path in paths {
        let Some(record) = device_record(&connection, &path) else {
            continue;
        };
        records.push(record);
    }
    Some(records)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn device_record(
    connection: &zbus::blocking::Connection,
    path: &zbus::zvariant::OwnedObjectPath,
) -> Option<DisplayRecord> {
    use std::collections::HashMap;

    use zbus::zvariant::OwnedValue;

    let reply = connection
        .call_method(
            Some("org.freedesktop.ColorManager"),
            path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &("org.freedesktop.ColorManager.Device",),
        )
        .ok()?;
    let props: HashMap<String, OwnedValue> = reply.body().deserialize().ok()?;
    let kind = owned_string(props.get("Kind")?)?;
    let enabled = owned_bool(props.get("Enabled")?)?;
    let mut names = Vec::new();
    if let Some(id) = props.get("Id").and_then(owned_string) {
        if !id.is_empty() {
            names.push(id);
        }
    }
    if let Some(model) = props.get("Model").and_then(owned_string) {
        if !model.is_empty() {
            names.push(model);
        }
    }
    if let Some(metadata) = props.get("Metadata").and_then(owned_map) {
        names.extend(metadata.into_values().filter(|name| !name.is_empty()));
    }
    let file = props
        .get("Profiles")
        .and_then(owned_paths)
        .and_then(|profiles| profiles.first().cloned())
        .and_then(|profile| profile_filename(connection, &profile));
    Some(DisplayRecord {
        names,
        kind,
        enabled,
        file,
    })
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn profile_filename(
    connection: &zbus::blocking::Connection,
    path: &zbus::zvariant::OwnedObjectPath,
) -> Option<String> {
    use zbus::zvariant::OwnedValue;

    let reply = connection
        .call_method(
            Some("org.freedesktop.ColorManager"),
            path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.ColorManager.Profile", "Filename"),
        )
        .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    let name = String::try_from(value).ok()?;
    let name = name.strip_prefix("file://").unwrap_or(&name);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn owned_string(value: &zbus::zvariant::OwnedValue) -> Option<String> {
    String::try_from(value.try_clone().ok()?).ok()
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn owned_bool(value: &zbus::zvariant::OwnedValue) -> Option<bool> {
    bool::try_from(value.try_clone().ok()?).ok()
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn owned_map(
    value: &zbus::zvariant::OwnedValue,
) -> Option<std::collections::HashMap<String, String>> {
    std::collections::HashMap::try_from(value.try_clone().ok()?).ok()
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn owned_paths(value: &zbus::zvariant::OwnedValue) -> Option<Vec<zbus::zvariant::OwnedObjectPath>> {
    Vec::try_from(value.try_clone().ok()?).ok()
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn x11_profile() -> Option<Vec<u8>> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt;

    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = conn
        .intern_atom(true, b"_ICC_PROFILE")
        .ok()?
        .reply()
        .ok()?
        .atom;
    if atom == x11rb::NONE {
        return None;
    }
    let mut length = 65_536u32;
    loop {
        let reply = conn
            .get_property(false, root, atom, x11rb::NONE, 0, length)
            .ok()?
            .reply()
            .ok()?;
        if reply.format != 8 {
            return None;
        }
        if reply.bytes_after == 0 {
            return Some(reply.value);
        }
        let next = length.saturating_add(reply.bytes_after.div_ceil(4));
        if next == length || next > 4_000_000 {
            return None;
        }
        length = next;
    }
}
