use std::collections::HashMap;
use std::time::Duration;

use pudduscroll_core::{FrameId, Layout};
use web_time::Instant;

use crate::library::{Blob, PhotoDisk};

pub(super) const HISTORY_WINDOW: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryKind {
    Zoom,
    Grid,
    Border(u64),
}

#[derive(Clone)]
pub(super) struct HistoryPhoto(pub(super) Blob);

impl HistoryPhoto {
    pub(super) fn from_blob(blob: &Blob) -> Self {
        Self(blob.without_proxy())
    }

    pub(super) fn into_blob(self) -> Blob {
        self.0
    }
}

#[derive(Clone)]
pub(super) struct Edit {
    pub(super) layout: Layout,
    pub(super) photos: HashMap<FrameId, HistoryPhoto>,
    pub(super) disk: HashMap<FrameId, PhotoDisk>,
    pub(super) grid_cells: i32,
}

impl Edit {
    pub(super) fn differs(&self, other: &Self) -> bool {
        self.layout != other.layout
            || self.grid_cells != other.grid_cells
            || history_photo_stamp(&self.photos) != history_photo_stamp(&other.photos)
    }
}

pub(super) struct EditHistory<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    open: Option<(HistoryKind, Instant)>,
    limit: usize,
}

impl<T> EditHistory<T> {
    pub(super) fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            open: None,
            limit,
        }
    }

    pub(super) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.open = None;
    }

    pub(super) fn checkpoint(&mut self, current: T) {
        self.undo.push(current);
        trim(&mut self.undo, self.limit);
        self.redo.clear();
        self.open = None;
    }

    pub(super) fn absorb(&mut self, kind: HistoryKind, now: Instant, window: Duration) -> bool {
        let Some((open, at)) = self.open else {
            return false;
        };
        if open != kind || now.saturating_duration_since(at) >= window {
            return false;
        }
        self.open = Some((kind, now));
        true
    }

    pub(super) fn arm(&mut self, kind: HistoryKind, now: Instant) {
        self.open = Some((kind, now));
    }

    pub(super) fn take_undo(&mut self, current: T) -> Option<T> {
        self.open = None;
        transfer_step(&mut self.undo, &mut self.redo, self.limit, current)
    }

    pub(super) fn take_redo(&mut self, current: T) -> Option<T> {
        self.open = None;
        transfer_step(&mut self.redo, &mut self.undo, self.limit, current)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.undo.iter_mut().chain(self.redo.iter_mut())
    }
}

fn transfer_step<T>(from: &mut Vec<T>, to: &mut Vec<T>, limit: usize, current: T) -> Option<T> {
    let target = from.pop()?;
    to.push(current);
    trim(to, limit);
    Some(target)
}

fn trim<T>(stack: &mut Vec<T>, limit: usize) {
    if stack.len() > limit {
        let extra = stack.len() - limit;
        stack.drain(0..extra);
    }
}

fn sorted_stamp<T>(photos: &HashMap<FrameId, T>, uid: impl Fn(&T) -> u64) -> Vec<(u64, u64)> {
    let mut stamp: Vec<_> = photos.iter().map(|(id, item)| (id.0, uid(item))).collect();
    stamp.sort_unstable();
    stamp
}

pub(super) fn history_photo_stamp(photos: &HashMap<FrameId, HistoryPhoto>) -> Vec<(u64, u64)> {
    sorted_stamp(photos, |photo| photo.0.uid)
}

pub(super) fn photo_stamp(photos: &HashMap<FrameId, Blob>) -> Vec<(u64, u64)> {
    sorted_stamp(photos, |blob| blob.uid)
}

pub(super) fn default_snapshot_name() -> String {
    let secs = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let days = (secs / 86_400) as i32;
    let tod = secs % 86_400;
    let hh = tod / 3_600;
    let mm = (tod % 3_600) / 60;
    let ss = tod % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{day:02}/{month:02}/{year} {hh:02}:{mm:02}:{ss:02}")
}

fn civil_from_days(days: i32) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::{EditHistory, HISTORY_WINDOW, HistoryKind};
    use std::time::Duration;

    use web_time::Instant;

    #[test]
    fn undo_and_redo_roundtrip_and_a_new_edit_drops_redo() {
        let mut history = EditHistory::new(50);
        history.checkpoint(0);
        assert_eq!(history.take_undo(1), Some(0));
        assert_eq!(history.take_redo(0), Some(1));
        history.checkpoint(1);
        assert_eq!(history.take_redo(2), None);
        assert_eq!(history.take_undo(2), Some(1));
    }

    #[test]
    fn repeated_edits_inside_the_window_are_one_step() {
        let mut history = EditHistory::new(50);
        let start = Instant::now();
        assert!(!history.absorb(HistoryKind::Zoom, start, HISTORY_WINDOW));
        history.checkpoint(0);
        history.arm(HistoryKind::Zoom, start);
        assert!(history.absorb(
            HistoryKind::Zoom,
            start + Duration::from_millis(200),
            HISTORY_WINDOW
        ));
        assert_eq!(history.take_undo(4), Some(0));
        assert!(!history.absorb(
            HistoryKind::Zoom,
            start + Duration::from_millis(200) + HISTORY_WINDOW,
            HISTORY_WINDOW
        ));
    }

    #[test]
    fn history_keeps_the_newest_steps() {
        let mut history = EditHistory::new(2);
        history.checkpoint(1);
        history.checkpoint(2);
        history.checkpoint(3);
        assert_eq!(history.take_undo(4), Some(3));
        assert_eq!(history.take_undo(3), Some(2));
        assert_eq!(history.take_undo(2), None);
    }
}
