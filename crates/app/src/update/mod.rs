use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

mod archive;
mod install;
mod release;
#[cfg(test)]
mod tests;

use install::{clear_attempt, read_attempt};
use release::{Step, Version, plan};

const LATEST: &str = "https://api.github.com/repos/DPuddinu/pudduscroll/releases/latest";
const MAX_BYTES: u64 = 80 * 1024 * 1024;
const DOWNLOAD_PREFIX: &str = "https://github.com/DPuddinu/pudduscroll/releases/download/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) version: String,
    pub(crate) notes: String,
    tag: String,
    asset: String,
}

#[derive(Clone, Debug)]
pub(crate) enum Event {
    Available(Offer),
    Installing(String),
    Restart,
    Failed(String),
}

#[must_use]
pub(crate) fn start() -> Option<Receiver<Event>> {
    if cfg!(debug_assertions) {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || check(&tx));
    Some(rx)
}

#[must_use]
pub(crate) fn apply(offer: Offer) -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(Event::Installing(offer.version.clone()));
        match install_offer(&offer) {
            Ok(()) => {
                let _ = tx.send(Event::Restart);
            }
            Err(error) => {
                let _ = tx.send(Event::Failed(error));
            }
        }
    });
    rx
}

fn check(tx: &Sender<Event>) {
    let body = match fetch_bytes(
        LATEST,
        Duration::from_secs(20),
        "application/vnd.github+json",
    ) {
        Ok(body) => body,
        Err(error) => {
            let _ = tx.send(Event::Failed(error));
            return;
        }
    };
    let Ok(text) = String::from_utf8(body) else {
        let _ = tx.send(Event::Failed(
            "Could not read the GitHub release".to_string(),
        ));
        return;
    };
    match plan(
        &text,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        read_attempt(),
    ) {
        Step::Quiet => {}
        Step::UpToDate => clear_attempt(),
        Step::Tell(message) => {
            let _ = tx.send(Event::Failed(message));
        }
        Step::Offer(offer) => {
            let _ = tx.send(Event::Available(offer));
        }
    }
}

fn install_offer(offer: &Offer) -> Result<(), String> {
    let Some(version) = Version::parse(&offer.version) else {
        return Err("Could not read the update version".to_string());
    };
    install::install(version, &offer.tag, &offer.asset)
}

fn fetch_bytes(url: &str, timeout: Duration, accept: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(timeout)
        .build();
    let response = agent
        .get(url)
        .set(
            "User-Agent",
            concat!("pudduscroll/", env!("CARGO_PKG_VERSION")),
        )
        .set("Accept", accept)
        .call()
        .map_err(|error| format!("Could not reach GitHub: {error}"))?;
    if let Some(length) = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        && length > MAX_BYTES
    {
        return Err("The update is larger than 80 MB".to_string());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not download the update: {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("The update is larger than 80 MB".to_string());
    }
    if bytes.is_empty() {
        return Err("The update download was empty".to_string());
    }
    Ok(bytes)
}

fn download_url(tag: &str, asset: &str) -> String {
    format!("{DOWNLOAD_PREFIX}{tag}/{asset}")
}
