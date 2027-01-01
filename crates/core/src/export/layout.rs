use std::collections::HashMap;
use std::hash::BuildHasher;
use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};

use crate::{
    FrameId, FrameImages, Layout, PROXY_LONG_EDGE, frame_intersects_canvas, render_layout,
    shrink_long_edge,
};

use super::encode::encode_rendered;
use super::{EncodedCanvas, ExportError, ExportSettings, Raster, canvas_file_name};

pub fn image_from_bytes(bytes: &[u8]) -> Result<RgbaImage, ExportError> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let image = image.into_rgba8();
    if image.width() == 0 || image.height() == 0 {
        return Err(ExportError::Encode("image has no pixels".to_string()));
    }
    Ok(image)
}

pub fn decode_frame_images<S: BuildHasher>(
    encoded: &HashMap<FrameId, Arc<[u8]>, S>,
    on_photo: &(impl Fn(usize, usize) + Sync),
) -> Result<FrameImages, ExportError> {
    let jobs: Vec<(FrameId, &[u8])> = encoded.iter().map(|(id, bytes)| (*id, &**bytes)).collect();
    let total = jobs.len();
    let workers = export_workers(total).min(3);
    if workers == 1 {
        let mut images = FrameImages::with_capacity(total);
        for (done, (id, bytes)) in jobs.into_iter().enumerate() {
            images.insert(id, Arc::new(image_from_bytes(bytes)?));
            on_photo(done + 1, total);
        }
        return Ok(images);
    }
    let next = &AtomicUsize::new(0);
    let finished = &AtomicUsize::new(0);
    let jobs = &jobs;
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || -> Result<Vec<(FrameId, RgbaImage)>, ExportError> {
                    let mut part = Vec::new();
                    while let Some((id, bytes)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        part.push((*id, image_from_bytes(bytes)?));
                        note_slide(finished, total, on_photo);
                    }
                    Ok(part)
                })
            })
            .collect();
        let mut images = FrameImages::with_capacity(total);
        for worker in workers {
            let part = worker
                .join()
                .map_err(|_panic| ExportError::Encode("decode worker stopped".to_string()))??;
            for (id, image) in part {
                images.insert(id, Arc::new(image));
            }
        }
        Ok(images)
    })
}

pub fn raster_from_bytes(bytes: &[u8]) -> Result<Raster, ExportError> {
    let image = image_from_bytes(bytes)?;
    let width = image.width();
    let height = image.height();
    let proxy = shrink_long_edge(image, PROXY_LONG_EDGE);
    Ok(Raster {
        width,
        height,
        proxy,
    })
}

pub fn export_layout_canvases(
    layout: &Layout,
    images: &FrameImages,
    settings: ExportSettings,
) -> Result<Vec<EncodedCanvas>, ExportError> {
    export_layout_canvases_with(layout, images, settings, &|_, _| {})
}

pub fn export_layout_canvases_with(
    layout: &Layout,
    images: &FrameImages,
    settings: ExportSettings,
    on_slide: &(impl Fn(usize, usize) + Sync),
) -> Result<Vec<EncodedCanvas>, ExportError> {
    let count = layout.canvas_count;
    let finished = &AtomicUsize::new(0);
    let workers = export_workers(count);
    if workers == 1 {
        let mut canvases = Vec::with_capacity(count);
        for index in 0..count {
            canvases.push(encode_layout_canvas(layout, images, settings, index)?);
            note_slide(finished, count, on_slide);
        }
        return Ok(canvases);
    }
    let mut encoded = Vec::new();
    encoded.resize_with(count, || None);
    let chunk = count.div_ceil(workers);
    std::thread::scope(|scope| -> Result<(), ExportError> {
        let mut joins = Vec::new();
        for worker in 0..workers {
            let start = worker * chunk;
            if start >= count {
                break;
            }
            let end = (start + chunk).min(count);
            joins.push(scope.spawn(
                move || -> Result<Vec<(usize, EncodedCanvas)>, ExportError> {
                    let mut part = Vec::with_capacity(end - start);
                    for index in start..end {
                        part.push((
                            index,
                            encode_layout_canvas(layout, images, settings, index)?,
                        ));
                        note_slide(finished, count, on_slide);
                    }
                    Ok(part)
                },
            ));
        }
        for join in joins {
            let part = join
                .join()
                .map_err(|_panic| ExportError::Encode("export worker stopped".to_string()))??;
            for (index, canvas) in part {
                encoded[index] = Some(canvas);
            }
        }
        Ok(())
    })?;
    let mut canvases = Vec::with_capacity(count);
    for slot in encoded {
        let Some(canvas) = slot else {
            return Err(ExportError::Encode("missing canvas".to_string()));
        };
        canvases.push(canvas);
    }
    Ok(canvases)
}

pub fn export_layout_canvases_streaming<F>(
    layout: &Layout,
    settings: ExportSettings,
    load_frame: F,
    on_slide: &(impl Fn(usize, usize) + Sync),
) -> Result<Vec<EncodedCanvas>, ExportError>
where
    F: Fn(FrameId) -> Result<Option<Arc<[u8]>>, ExportError>,
{
    let count = layout.canvas_count;
    let ratio = layout.ratio.value();
    let mut last_canvas: HashMap<FrameId, usize> = HashMap::new();
    let mut per_canvas: Vec<Vec<FrameId>> = Vec::with_capacity(count);
    for index in 0..count {
        let mut ids = Vec::new();
        for frame in &layout.frames {
            if frame.photo.is_some() && frame_intersects_canvas(frame, index, ratio) {
                ids.push(frame.id);
                last_canvas.insert(frame.id, index);
            }
        }
        per_canvas.push(ids);
    }

    let mut cache: FrameImages = FrameImages::new();
    let mut canvases = Vec::with_capacity(count);
    for (index, ids) in per_canvas.into_iter().enumerate() {
        for frame_id in ids {
            if !cache.contains_key(&frame_id)
                && let Some(bytes) = load_frame(frame_id)?
            {
                cache.insert(frame_id, Arc::new(image_from_bytes(&bytes)?));
            }
        }
        canvases.push(encode_layout_canvas(layout, &cache, settings, index)?);
        cache.retain(|frame_id, _| last_canvas.get(frame_id).is_some_and(|&last| last > index));
        on_slide(index + 1, count);
    }
    Ok(canvases)
}

fn note_slide(finished: &AtomicUsize, total: usize, on_slide: &(impl Fn(usize, usize) + Sync)) {
    let done = finished.fetch_add(1, Ordering::Relaxed) + 1;
    on_slide(done, total);
}

fn export_workers(canvas_count: usize) -> usize {
    if canvas_count <= 1 {
        return 1;
    }
    #[cfg(target_arch = "wasm32")]
    {
        canvas_count.min(1)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .clamp(1, canvas_count)
    }
}

fn encode_layout_canvas(
    layout: &Layout,
    images: &FrameImages,
    settings: ExportSettings,
    index: usize,
) -> Result<EncodedCanvas, ExportError> {
    let rendered = render_layout(layout, index, images, settings.width);
    Ok(EncodedCanvas {
        file_name: canvas_file_name("", index, settings.format),
        bytes: encode_rendered(&rendered, settings)?,
    })
}

pub fn estimate_layout_bytes(
    layout: &Layout,
    images: &FrameImages,
    settings: ExportSettings,
) -> Result<u64, ExportError> {
    estimate_layout_bytes_with(layout, images, settings, &|_, _| {})
}

pub fn estimate_layout_bytes_with(
    layout: &Layout,
    images: &FrameImages,
    settings: ExportSettings,
    on_slide: &(impl Fn(usize, usize) + Sync),
) -> Result<u64, ExportError> {
    let canvases = export_layout_canvases_with(layout, images, settings, on_slide)?;
    Ok(canvases
        .iter()
        .map(|canvas| canvas.bytes.len() as u64)
        .sum())
}
