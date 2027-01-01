#[cfg(windows)]
use std::path::{Path, PathBuf};

pub(crate) fn advanced_color_is_active(flags: u32) -> bool {
    const ENABLED: u32 = 1 << 1;
    const FORCED_OFF: u32 = 1 << 3;
    flags & FORCED_OFF == 0 && flags & ENABLED != 0
}

#[cfg(windows)]
pub(crate) fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    let path = device
        .and_then(|device| profile_path(Some(device)))
        .or_else(|| profile_path(None))?;
    read_profile(&path)
}

#[cfg(windows)]
fn read_profile(path: &Path) -> Option<Vec<u8>> {
    if let Ok(bytes) = std::fs::read(path) {
        return Some(bytes);
    }
    let name = path.file_name()?;
    let root = std::env::var_os("SystemRoot")?;
    std::fs::read(
        PathBuf::from(root)
            .join("System32")
            .join("spool")
            .join("drivers")
            .join("color")
            .join(name),
    )
    .ok()
}

#[cfg(windows)]
fn profile_path(device: Option<&str>) -> Option<PathBuf> {
    let driver = device.unwrap_or("DISPLAY");
    let wide: Vec<u16> = driver.encode_utf16().chain(std::iter::once(0)).collect();
    // Safety: `wide` is null-terminated and outlives the DC. The DC is deleted before return.
    // The filename buffer is writable for the character count GDI reports.
    unsafe {
        use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC};
        use windows::Win32::UI::ColorSystem::GetICMProfileW;
        use windows::core::{PCWSTR, PWSTR};

        let hdc = CreateDCW(PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), None);
        if hdc.is_invalid() {
            return None;
        }
        let mut size = 0u32;
        let _ = GetICMProfileW(hdc, &mut size, None);
        if size < 2 {
            let _ = DeleteDC(hdc);
            return None;
        }
        let mut buffer = vec![0u16; size as usize];
        let ok = GetICMProfileW(hdc, &mut size, Some(PWSTR(buffer.as_mut_ptr())));
        let _ = DeleteDC(hdc);
        if !ok.as_bool() {
            return None;
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        let name = String::from_utf16(&buffer[..end]).ok()?;
        if name.is_empty() {
            None
        } else {
            Some(PathBuf::from(name))
        }
    }
}

#[cfg(windows)]
pub(crate) fn advanced_color(device: Option<&str>) -> Option<bool> {
    let paths = active_paths()?;
    let mut saw = false;
    let mut all_managed = true;
    for path in &paths {
        let Some(name) = source_gdi_name(path) else {
            continue;
        };
        if device.is_some_and(|device| !name.eq_ignore_ascii_case(device)) {
            continue;
        }
        let managed = target_is_managed(path);
        if device.is_some() {
            return Some(managed);
        }
        saw = true;
        all_managed &= managed;
    }
    saw.then_some(all_managed)
}

#[cfg(windows)]
fn active_paths() -> Option<Vec<windows::Win32::Devices::Display::DISPLAYCONFIG_PATH_INFO>> {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, GetDisplayConfigBufferSizes,
        QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
    };
    use windows::Win32::Foundation::ERROR_SUCCESS;

    // Safety: the path and mode buffers are live for the call, and their lengths are the counts
    // passed to QueryDisplayConfig. A null topology id is valid for active-path queries.
    unsafe {
        for _ in 0..2 {
            let mut path_count = 0u32;
            let mut mode_count = 0u32;
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                != ERROR_SUCCESS
                || path_count == 0
            {
                return None;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
            let status = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            );
            if status == ERROR_SUCCESS {
                paths.truncate(path_count as usize);
                return Some(paths);
            }
        }
        None
    }
}

#[cfg(windows)]
fn source_gdi_name(
    path: &windows::Win32::Devices::Display::DISPLAYCONFIG_PATH_INFO,
) -> Option<String> {
    use std::mem::size_of;

    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DisplayConfigGetDeviceInfo,
    };

    let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: u32::try_from(size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>()).unwrap_or(0),
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..DISPLAYCONFIG_SOURCE_DEVICE_NAME::default()
    };
    // Safety: `header` is the first field of `name`, and `header.size` is the size of that whole
    // object. `name` stays live for the call.
    let status = unsafe { DisplayConfigGetDeviceInfo(&mut name.header) };
    if status != 0 {
        return None;
    }
    let end = name
        .viewGdiDeviceName
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.viewGdiDeviceName.len());
    let text = String::from_utf16(&name.viewGdiDeviceName[..end]).ok()?;
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(windows)]
fn target_is_managed(path: &windows::Win32::Devices::Display::DISPLAYCONFIG_PATH_INFO) -> bool {
    use std::mem::size_of;

    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DisplayConfigGetDeviceInfo,
    };

    let mut info = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            size: u32::try_from(size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>()).unwrap_or(0),
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default()
    };
    // Safety: `header` is the first field of `info`, and `header.size` is the size of that whole
    // object. `info` stays live for the call. The flag word is the union's integer view.
    unsafe {
        if DisplayConfigGetDeviceInfo(&mut info.header) != 0 {
            return false;
        }
        advanced_color_is_active(info.Anonymous.value)
    }
}
