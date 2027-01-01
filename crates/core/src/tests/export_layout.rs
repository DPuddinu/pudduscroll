use super::*;

#[test]
fn jpeg_exif_orientation_makes_a_phone_portrait_upright() {
    let bytes = jpeg_with_orientation(40, 20, [200, 40, 40, 255], 6);
    let decoded = image_from_bytes(&bytes).unwrap();
    assert_eq!(decoded.dimensions(), (20, 40));
    let raster = raster_from_bytes(&bytes).unwrap();
    assert_eq!((raster.width, raster.height), (20, 40));
}

#[test]
fn proxy_shrink_keeps_original_dimensions() {
    let shrunk = shrink_long_edge(solid(4096, 1024, [9, 8, 7, 255]), PROXY_LONG_EDGE);
    assert_eq!((shrunk.width(), shrunk.height()), (1280, 320));
    let kept = shrink_long_edge(solid(32, 16, [1, 2, 3, 255]), PROXY_LONG_EDGE);
    assert_eq!((kept.width(), kept.height()), (32, 16));

    let raster = raster_from_bytes(&png_bytes(&solid(4096, 1024, [9, 8, 7, 255]))).unwrap();
    assert_eq!((raster.width, raster.height), (4096, 1024));
    assert_eq!((raster.proxy.width(), raster.proxy.height()), (1280, 320));
    assert_eq!(pixel(&raster.proxy, 10, 10), [9, 8, 7, 255]);
}

#[test]
fn proxy_buffer_samples_the_original_split() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(2);
    let id = layout.add_frame(0);
    layout.set_frame_rect(id, 0.0, 0.25, 2.0, 0.5);
    layout.fill_frame(id, "split", 40, 10);
    let mut proxy = RgbaImage::new(20, 5);
    for (x, _, pixel) in proxy.enumerate_pixels_mut() {
        *pixel = if x < 10 {
            Rgba([220, 20, 20, 255])
        } else {
            Rgba([20, 40, 220, 255])
        };
    }
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(proxy));
    let first = render_layout(&layout, 0, &images, 40);
    let second = render_layout(&layout, 1, &images, 40);
    assert_eq!(pixel(&first, 8, 20), [220, 20, 20, 255]);
    assert_eq!(pixel(&first, 30, 20), [220, 20, 20, 255]);
    assert_eq!(pixel(&second, 8, 20), [20, 40, 220, 255]);
}

#[test]
fn export_reports_each_slide_once() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "solid", 8, 8);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(8, 8, [20, 30, 40, 255])));
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let files = export_layout_canvases_with(
        &layout,
        &images,
        ExportSettings {
            width: 8,
            quality: 90,
            format: ExportFormat::Png,
        },
        &|done, total| {
            assert_eq!(total, 3);
            assert!((1..=3).contains(&done));
            seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        },
    )
    .unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 3);
}

#[test]
fn single_decode_keeps_the_frame() {
    let mut encoded = std::collections::HashMap::new();
    let bytes = png_bytes(&solid(4, 3, [20, 30, 40, 255]));
    encoded.insert(FrameId(1), Arc::from(bytes));
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let images = decode_frame_images(&encoded, &|done, total| {
        assert_eq!(total, 1);
        assert_eq!(done, 1);
        seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    })
    .unwrap();
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 1);
    let image = &images[&FrameId(1)];
    assert_eq!(image.dimensions(), (4, 3));
    assert_eq!(pixel(image, 1, 1), [20, 30, 40, 255]);
}

#[test]
fn parallel_decode_keeps_every_frame() {
    let mut encoded = std::collections::HashMap::new();
    for index in 0..5u8 {
        let bytes = png_bytes(&solid(4, 3, [index * 40, 10, 20, 255]));
        encoded.insert(FrameId(u64::from(index)), Arc::from(bytes));
    }
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let images = decode_frame_images(&encoded, &|done, total| {
        assert_eq!(total, 5);
        assert!((1..=5).contains(&done));
        seen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    })
    .unwrap();
    assert_eq!(seen.load(std::sync::atomic::Ordering::Relaxed), 5);
    for index in 0..5u8 {
        let image = &images[&FrameId(u64::from(index))];
        assert_eq!(image.dimensions(), (4, 3));
        assert_eq!(pixel(image, 1, 1), [index * 40, 10, 20, 255]);
    }
}

#[test]
fn jpeg_export_keeps_a_flat_color() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "red", 32, 32);
    let mut images = FrameImages::new();
    images.insert(id, Arc::new(solid(32, 32, [200, 40, 40, 255])));
    let files = export_layout_canvases(
        &layout,
        &images,
        ExportSettings {
            width: 32,
            quality: 90,
            format: ExportFormat::Jpeg,
        },
    )
    .unwrap();
    let decoded = image::load_from_memory(&files[0].bytes).unwrap().to_rgba8();
    let sample = pixel(&decoded, 16, 16);
    assert!(
        sample[0] > 180 && sample[1] < 80 && sample[2] < 80,
        "{sample:?}"
    );
}

#[test]
fn encoded_bytes_export_matches_the_decoded_image() {
    let image = solid(8, 8, [12, 34, 56, 255]);
    let bytes = png_bytes(&image);
    let decoded = image_from_bytes(&bytes).unwrap();
    assert_eq!(decoded.dimensions(), (8, 8));
    assert_eq!(pixel(&decoded, 3, 3), [12, 34, 56, 255]);

    let mut layout = Layout::new(AspectRatio::SQUARE);
    let id = layout.add_frame(0);
    layout.fill_frame(id, "solid", 8, 8);
    let mut from_image = FrameImages::new();
    from_image.insert(id, Arc::new(image));
    let mut from_bytes = FrameImages::new();
    from_bytes.insert(id, Arc::new(decoded));
    let settings = ExportSettings {
        width: 16,
        quality: 100,
        format: ExportFormat::Png,
    };
    let exported = export_layout_canvases(&layout, &from_image, settings).unwrap();
    let decoded_export = export_layout_canvases(&layout, &from_bytes, settings).unwrap();
    assert_eq!(exported.len(), decoded_export.len());
    assert_eq!(exported[0].bytes, decoded_export[0].bytes);
}

#[test]
fn streaming_export_matches_full_export_and_loads_each_frame_once() {
    let mut layout = Layout::new(AspectRatio::SQUARE);
    layout.set_canvas_count(3);
    let span = layout.add_frame(0);
    layout.set_frame_rect(span, 0.5, 0.1, 1.0, 0.8);
    layout.fill_frame(span, "span.png", 40, 40);
    let right = layout.add_frame(2);
    layout.set_frame_rect(right, 2.1, 0.1, 0.8, 0.8);
    layout.fill_frame(right, "right.png", 40, 40);

    let mut encoded: std::collections::HashMap<FrameId, Arc<[u8]>> =
        std::collections::HashMap::new();
    encoded.insert(
        span,
        Arc::from(png_bytes(&solid(40, 40, [200, 40, 20, 255]))),
    );
    encoded.insert(
        right,
        Arc::from(png_bytes(&solid(40, 40, [20, 80, 210, 255]))),
    );
    let settings = ExportSettings {
        width: 80,
        quality: 90,
        format: ExportFormat::Png,
    };

    let decoded = decode_frame_images(&encoded, &|_, _| {}).unwrap();
    let expected = export_layout_canvases(&layout, &decoded, settings).unwrap();

    let loads = std::sync::Mutex::new(std::collections::HashMap::<FrameId, usize>::new());
    let progress = std::sync::Mutex::new(Vec::new());
    let streamed = export_layout_canvases_streaming(
        &layout,
        settings,
        |id| {
            *loads.lock().unwrap().entry(id).or_insert(0) += 1;
            Ok(encoded.get(&id).cloned())
        },
        &|done, total| progress.lock().unwrap().push((done, total)),
    )
    .unwrap();

    assert_eq!(streamed.len(), expected.len());
    for (a, b) in streamed.iter().zip(expected.iter()) {
        assert_eq!(a.file_name, b.file_name);
        assert_eq!(a.bytes, b.bytes);
    }
    let loads = loads.into_inner().unwrap();
    assert_eq!(loads.get(&span), Some(&1));
    assert_eq!(loads.get(&right), Some(&1));
    assert_eq!(progress.into_inner().unwrap(), vec![(1, 3), (2, 3), (3, 3)]);
}
