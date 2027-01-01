use std::path::PathBuf;

use crate::library::{Blob, Library, load_blob};

pub(super) enum CoverJob {
    Template {
        index: usize,
        path: PathBuf,
        name: String,
    },
    Carousel {
        index: usize,
        path: PathBuf,
    },
    Snapshot {
        carousel: usize,
        snapshot: usize,
        path: PathBuf,
    },
}

#[derive(Clone, Copy)]
enum CoverKind {
    Template(usize),
    Carousel(usize),
    Snapshot { carousel: usize, snapshot: usize },
}

fn load_cover_job(job: CoverJob) -> Result<(CoverKind, Blob), String> {
    match job {
        CoverJob::Template { index, path, name } => {
            let mut blob = load_blob(&path)?;
            blob.name = name;
            Ok((CoverKind::Template(index), blob))
        }
        CoverJob::Carousel { index, path } => Ok((CoverKind::Carousel(index), load_blob(&path)?)),
        CoverJob::Snapshot {
            carousel,
            snapshot,
            path,
        } => Ok((
            CoverKind::Snapshot { carousel, snapshot },
            load_blob(&path)?,
        )),
    }
}

fn apply_cover(library: &mut Library, kind: CoverKind, blob: Blob) {
    match kind {
        CoverKind::Template(index) => library.templates[index].cover = blob,
        CoverKind::Carousel(index) => library.carousels[index].cover = Some(blob),
        CoverKind::Snapshot { carousel, snapshot } => {
            library.carousels[carousel].snapshots[snapshot].cover = Some(blob);
        }
    }
}

pub(super) fn fill_covers(library: &mut Library, jobs: Vec<CoverJob>) -> Result<(), String> {
    if jobs.is_empty() {
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::Mutex;
        let workers = std::thread::available_parallelism()
            .map_or(2, |count| count.get().clamp(1, 3))
            .min(jobs.len());
        if workers <= 1 {
            for job in jobs {
                let (kind, blob) = load_cover_job(job)?;
                apply_cover(library, kind, blob);
            }
            return Ok(());
        }
        let queue = Mutex::new(jobs.into_iter());
        let results: Result<Vec<(CoverKind, Blob)>, String> = std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            for _ in 0..workers {
                let queue = &queue;
                handles.push(
                    scope.spawn(move || -> Result<Vec<(CoverKind, Blob)>, String> {
                        let mut loaded = Vec::new();
                        loop {
                            let next = queue
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .next();
                            let Some(job) = next else {
                                break;
                            };
                            loaded.push(load_cover_job(job)?);
                        }
                        Ok(loaded)
                    }),
                );
            }
            let mut all = Vec::new();
            for handle in handles {
                let part = handle
                    .join()
                    .map_err(|_join| "Cover decode stopped".to_string())??;
                all.extend(part);
            }
            Ok(all)
        });
        for (kind, blob) in results? {
            apply_cover(library, kind, blob);
        }
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    {
        for job in jobs {
            let (kind, blob) = load_cover_job(job)?;
            apply_cover(library, kind, blob);
        }
        Ok(())
    }
}
