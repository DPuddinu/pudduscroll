use std::sync::mpsc::{self, Sender};

use crate::library::{SaveRequest, library_directory, write_snapshot};
use crate::ui::IncomingPhoto;

#[cfg(target_arch = "wasm32")]
struct SaveInbox {
    rx: mpsc::Receiver<SaveRequest>,
    photo_tx: Sender<IncomingPhoto>,
}

#[cfg(target_arch = "wasm32")]
static SAVE_INBOX: std::sync::Mutex<Option<SaveInbox>> = std::sync::Mutex::new(None);

pub(super) fn spawn_saver(photo_tx: Sender<IncomingPhoto>) -> Sender<SaveRequest> {
    let (tx, rx) = mpsc::channel::<SaveRequest>();
    start_saver(rx, photo_tx);
    tx
}

#[cfg(not(target_arch = "wasm32"))]
fn start_saver(rx: mpsc::Receiver<SaveRequest>, photo_tx: Sender<IncomingPhoto>) {
    std::thread::spawn(move || {
        while let Ok(request) = rx.recv() {
            deliver_save(request, &photo_tx);
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn start_saver(rx: mpsc::Receiver<SaveRequest>, photo_tx: Sender<IncomingPhoto>) {
    *SAVE_INBOX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(SaveInbox { rx, photo_tx });
}

fn deliver_save(request: SaveRequest, photo_tx: &Sender<IncomingPhoto>) {
    let generation = request.snapshot.generation;
    let had_images = request.snapshot.images.is_some();
    let root = library_directory();
    let result = write_snapshot(&root, &request.snapshot);
    if had_images {
        let _ = photo_tx.send(IncomingPhoto::Saved {
            generation,
            result: result.clone(),
        });
    }
    if let Some(ack) = request.ack {
        let _ = ack.send(result);
    }
}

#[cfg(target_arch = "wasm32")]
pub(in crate::ui) fn drive_saver() {
    let (pending, photo_tx) = {
        let mut inbox = SAVE_INBOX
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(saver) = inbox.as_mut() else {
            return;
        };
        let mut pending = Vec::new();
        while let Ok(request) = saver.rx.try_recv() {
            pending.push(request);
        }
        (pending, saver.photo_tx.clone())
    };
    for request in pending {
        deliver_save(request, &photo_tx);
    }
}
