use std::io::Cursor;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Read;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use crate::library::MAX_LINK_BYTES;
use crate::library::{Blob, blob_from_bytes};

const MAX_PASTE_BYTES: usize = 128 * 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const LINK_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) fn direct_image_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err("Enter an http or https image link".to_string());
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return Err("Enter an http or https image link".to_string());
    }
    if rest.is_empty()
        || rest
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == '\\')
    {
        return Err("Enter an http or https image link".to_string());
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.is_empty() || host.starts_with(':') {
        return Err("Enter an http or https image link".to_string());
    }
    Ok(())
}

pub(crate) fn linked_image(url: &str, bytes: Vec<u8>) -> Result<Blob, String> {
    direct_image_url(url)?;
    let mut blob = blob_from_bytes(&link_name(url), bytes)?;
    blob.source = Some(url.trim().to_string());
    Ok(blob)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_image(url: &str) -> Result<Vec<u8>, String> {
    direct_image_url(url)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(LINK_TIMEOUT)
        .timeout(LINK_TIMEOUT)
        .build();
    let response = agent
        .get(url.trim())
        .call()
        .map_err(|error| format!("Could not download the photo: {error}"))?;
    if direct_image_url(response.get_url()).is_err() {
        return Err("Could not download the photo".to_string());
    }
    if let Some(length) = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        && length > MAX_LINK_BYTES
    {
        return Err("Photo is larger than 32 MB".to_string());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_LINK_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not download the photo: {error}"))?;
    if bytes.len() as u64 > MAX_LINK_BYTES {
        return Err("Photo is larger than 32 MB".to_string());
    }
    Ok(bytes)
}

pub(crate) fn pasted_image(width: usize, height: usize, rgba: &[u8]) -> Result<Blob, String> {
    let width = u32::try_from(width).map_err(|_error| "Clipboard has no image".to_string())?;
    let height = u32::try_from(height).map_err(|_error| "Clipboard has no image".to_string())?;
    if width == 0 || height == 0 {
        return Err("Clipboard has no image".to_string());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Photo is too large".to_string())?;
    if expected > MAX_PASTE_BYTES {
        return Err("Photo is too large".to_string());
    }
    if rgba.len() != expected {
        return Err("Clipboard has no image".to_string());
    }
    let image = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| "Clipboard has no image".to_string())?;
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|error| format!("Could not read the clipboard: {error}"))?;
    blob_from_bytes("Pasted.png", bytes)
}

pub(crate) fn clipboard_image() -> Result<Blob, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut clipboard = arboard::Clipboard::new()
            .map_err(|error| format!("Could not read the clipboard: {error}"))?;
        let image = clipboard
            .get_image()
            .map_err(|_error| "Clipboard has no image".to_string())?;
        pasted_image(image.width, image.height, image.bytes.as_ref())
    }
    #[cfg(target_arch = "wasm32")]
    {
        Err("Copy an image first".to_string())
    }
}

pub(crate) fn clipboard_image_stamp() -> Option<u64> {
    #[cfg(windows)]
    {
        windows_clipboard_stamp()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn clipboard_has_image() -> bool {
    #[cfg(windows)]
    {
        clipboard_image_stamp().is_some()
    }
    #[cfg(all(not(windows), not(target_arch = "wasm32")))]
    {
        arboard::Clipboard::new()
            .ok()
            .and_then(|mut clipboard| clipboard.get_image().ok())
            .is_some()
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

#[cfg(windows)]
fn windows_clipboard_stamp() -> Option<u64> {
    let seq = clipboard_win::raw::seq_num()?;
    let png = clipboard_win::raw::register_format("PNG")
        .is_some_and(|format| clipboard_win::raw::is_format_avail(format.get()));
    let bitmap = clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_DIB)
        || clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_DIBV5)
        || clipboard_win::raw::is_format_avail(clipboard_win::formats::CF_BITMAP);
    (png || bitmap).then_some(u64::from(seq.get()))
}

fn link_name(url: &str) -> String {
    let path = url.trim().split(['?', '#']).next().unwrap_or("");
    let segment = path.rsplit('/').next().unwrap_or("").trim();
    let name: String = segment
        .chars()
        .filter(|ch| !ch.is_control() && *ch != '\\' && *ch != '"')
        .take(80)
        .collect();
    if name.is_empty() {
        "photo".to_string()
    } else {
        name
    }
}
