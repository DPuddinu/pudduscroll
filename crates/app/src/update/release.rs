use serde::Deserialize;

use super::Offer;

#[derive(Debug, Deserialize)]
struct ReleaseBody {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    pub(super) fn parse(text: &str) -> Option<Self> {
        let text = text.trim().strip_prefix('v').unwrap_or(text.trim());
        let mut parts = text.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Quiet,
    UpToDate,
    Tell(String),
    Offer(Offer),
}

pub(super) fn plan(
    body: &str,
    installed: &str,
    os: &str,
    arch: &str,
    tried: Option<Version>,
) -> Step {
    let Ok(release) = serde_json::from_str::<ReleaseBody>(body) else {
        return Step::Quiet;
    };
    if !tag_ok(&release.tag_name) {
        return Step::Quiet;
    }
    let (Some(remote), Some(running)) =
        (Version::parse(&release.tag_name), Version::parse(installed))
    else {
        return Step::Quiet;
    };
    if remote <= running {
        return Step::UpToDate;
    }
    if tried == Some(remote) {
        return Step::Tell(format!("Could not finish the update to {remote}"));
    }
    let Some(asset) = asset_name(os, arch) else {
        return Step::Quiet;
    };
    if !release.assets.iter().any(|item| item.name == asset) {
        return Step::Tell("The latest release has no build for this system".to_string());
    }
    Step::Offer(Offer {
        version: remote.to_string(),
        notes: release_notes(&release.body),
        tag: release.tag_name,
        asset: asset.to_owned(),
    })
}

pub(super) fn release_notes(body: &str) -> String {
    let text = body.trim();
    if text.is_empty() {
        return String::new();
    }
    let section = text.split_once("## New").map_or(text, |(_, rest)| rest);
    let mut lines = Vec::new();
    for line in section.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let item = line
            .strip_prefix('-')
            .or_else(|| line.strip_prefix('*'))
            .map_or(line, str::trim);
        if item.is_empty() {
            continue;
        }
        lines.push(format!("• {item}"));
    }
    lines.join("\n\n")
}

pub(super) fn tag_ok(tag: &str) -> bool {
    Version::parse(tag).is_some() && !tag.contains(['/', '\\', '?', '#', ' ', '%'])
}

pub(super) fn asset_name(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("pudduscroll-windows-x86_64.zip"),
        ("linux", "x86_64") => Some("pudduscroll-linux-x86_64.tar.gz"),
        ("macos", "aarch64") => Some("pudduscroll-macos-aarch64.zip"),
        ("macos", "x86_64") => Some("pudduscroll-macos-x86_64.zip"),
        _ => None,
    }
}
