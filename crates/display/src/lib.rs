#[cfg(target_os = "macos")]
mod macos;
#[cfg(test)]
mod tests;
#[cfg(any(
    test,
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ),
))]
mod unix;
#[cfg(any(test, windows))]
mod windows;

pub fn profile_bytes(device: Option<&str>) -> Option<Vec<u8>> {
    let bytes = platform_profile(device)?;
    if bytes.len() > 128 && bytes.get(36..40) == Some(b"acsp") {
        Some(bytes)
    } else {
        None
    }
}

pub fn compositor_is_srgb(device: Option<&str>) -> bool {
    #[cfg(windows)]
    {
        windows::advanced_color(device).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = device;
        false
    }
}

#[cfg(windows)]
fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    windows::platform_profile(device)
}

#[cfg(target_os = "macos")]
fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    macos::platform_profile(device)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    unix::platform_profile(device)
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ),
)))]
fn platform_profile(_device: Option<&str>) -> Option<Vec<u8>> {
    None
}
