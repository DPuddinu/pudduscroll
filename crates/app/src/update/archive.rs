use std::io::{Cursor, Read};

use super::MAX_BYTES;

pub(super) fn extract_binary(asset: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    match asset {
        "pudduscroll-linux-x86_64.tar.gz" => extract_tar_gz(bytes),
        "pudduscroll-windows-x86_64.zip"
        | "pudduscroll-macos-aarch64.zip"
        | "pudduscroll-macos-x86_64.zip" => extract_zip(bytes),
        _ => Err("The update archive is not a known package".to_string()),
    }
}

fn extract_zip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| format!("Could not read the update: {error}"))?;
    let mut best: Option<(usize, usize)> = None;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|error| format!("Could not read the update: {error}"))?;
        if file.is_dir() {
            continue;
        }
        let Some(rank) = binary_rank(file.name()) else {
            continue;
        };
        if best.as_ref().is_some_and(|(have, _)| *have <= rank) {
            continue;
        }
        best = Some((rank, index));
    }
    let Some((_, index)) = best else {
        return Err("The update archive has no app".to_string());
    };
    let mut file = archive
        .by_index(index)
        .map_err(|error| format!("Could not read the update: {error}"))?;
    if file.size() > MAX_BYTES {
        return Err("The update is larger than 80 MB".to_string());
    }
    let data = read_capped(&mut file)?;
    if data.is_empty() {
        return Err("The update archive has no app".to_string());
    }
    Ok(data)
}

fn extract_tar_gz(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|error| format!("Could not read the update: {error}"))?;
    let mut best: Option<(usize, Vec<u8>)> = None;
    for entry in entries {
        let mut entry = entry.map_err(|error| format!("Could not read the update: {error}"))?;
        let path = entry
            .path()
            .map_err(|error| format!("Could not read the update: {error}"))?;
        let rank = binary_rank(&path.to_string_lossy());
        let data = read_capped(&mut entry)?;
        let Some(rank) = rank else {
            continue;
        };
        if data.is_empty() || best.as_ref().is_some_and(|(have, _)| *have <= rank) {
            continue;
        }
        best = Some((rank, data));
    }
    best.map(|(_, data)| data)
        .ok_or_else(|| "The update archive has no app".to_string())
}

fn read_capped(reader: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read the update: {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("The update is larger than 80 MB".to_string());
    }
    Ok(bytes)
}

pub(super) fn binary_rank(name: &str) -> Option<usize> {
    if name.chars().any(|ch| ch == ':' || ch.is_control())
        || name
            .split(['/', '\\'])
            .any(|part| part.is_empty() || part == "..")
    {
        return None;
    }
    let file = name.rsplit(['/', '\\']).next()?;
    (file == "pudduscroll" || file == "pudduscroll.exe").then(|| name.split(['/', '\\']).count())
}
