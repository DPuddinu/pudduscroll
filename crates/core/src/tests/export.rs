use super::*;

#[test]
fn instagram_export_sizes() {
    let empty = Document::new(AspectRatio::FOUR_FIVE);
    assert_eq!(export_width(&empty), DEFAULT_EXPORT_WIDTH);
    assert_eq!(empty.ratio.export_size(export_width(&empty)), (1080, 1350));

    let mut wide = Document::new(AspectRatio::SQUARE);
    wide.set_canvas_count(2);
    let id = wide.add_photo("detail", 600, 600);
    wide.set_box(id, 0.0, 0.0, 0.5);
    let width = export_width(&wide);
    assert!(width > 1080);
    assert_eq!(width, 1200);
    let mut images = ImageMap::new();
    insert(&mut images, id, solid(600, 600, [20, 40, 60, 255]));
    let files = export_canvases(
        &wide,
        &images,
        ExportSettings {
            width,
            quality: 90,
            format: ExportFormat::Jpeg,
        },
    )
    .unwrap();
    assert_eq!(files.len(), 2);
    for file in &files {
        let encoded = image::load_from_memory(&file.bytes).unwrap().to_rgba8();
        assert_eq!(encoded.dimensions(), wide.ratio.export_size(width));
    }

    let mut low = Document::new(AspectRatio::SQUARE);
    let id = low.add_photo("low", 480, 480);
    assert!((low.photo(id).unwrap().w - 1.0).abs() < 1e-4);
    assert_eq!(export_width(&low), 480);
    assert!(export_width(&low) < 1080);
    let mut images = ImageMap::new();
    insert(&mut images, id, solid(480, 480, [8, 8, 8, 255]));
    let files = export_canvases(
        &low,
        &images,
        ExportSettings {
            width: export_width(&low),
            quality: 100,
            format: ExportFormat::Png,
        },
    )
    .unwrap();
    let encoded = image::load_from_memory(&files[0].bytes).unwrap().to_rgba8();
    assert_eq!(encoded.dimensions(), (480, 480));

    let mut pair = Document::new(AspectRatio::SQUARE);
    let half = pair.add_photo("half", 1000, 1000);
    let full = pair.add_photo("full", 1500, 1500);
    pair.set_box(half, 0.0, 0.0, 0.5);
    pair.set_box(full, 0.0, 0.0, 1.0);
    assert_eq!(export_width(&pair), 1500);

    let mut frame = Document::new(AspectRatio::FOUR_FIVE);
    let id = frame.add_photo("frame", 1200, 1200);
    assert!((frame.photo(id).unwrap().w - 1.0).abs() < 1e-4);
    let width = export_width(&frame);
    assert_eq!(width, 1200);
    let (export_w, export_h) = frame.ratio.export_size(width);
    assert_eq!(export_h, export_w * 5 / 4);
    let mut images = ImageMap::new();
    insert(&mut images, id, solid(1200, 1200, [30, 20, 10, 255]));
    let files = export_canvases(
        &frame,
        &images,
        ExportSettings {
            width,
            quality: 90,
            format: ExportFormat::Jpeg,
        },
    )
    .unwrap();
    let encoded = image::load_from_memory(&files[0].bytes).unwrap().to_rgba8();
    assert_eq!(encoded.dimensions(), (export_w, export_h));

    let mut cropped = Document::new(AspectRatio::SQUARE);
    let id = cropped.add_photo("crop", 2000, 2000);
    cropped.set_crop(
        id,
        Crop {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        },
    );
    assert_eq!(export_width(&cropped), 1000);

    let mut samples = Document::new(AspectRatio::FOUR_FIVE);
    samples.add_photo("night.jpg", 900, 900);
    samples.add_photo("dune.png", 800, 1200);
    samples.add_photo("harbor.png", 1200, 700);
    assert_eq!(
        samples.ratio.export_size(export_width(&samples)),
        (900, 1125)
    );
}

#[test]
fn byte_estimate_matches_encoded_carousel() {
    let mut doc = Document::new(AspectRatio::SQUARE);
    doc.set_canvas_count(2);
    let id = doc.add_photo("noise", 96, 96);
    doc.set_box(id, 0.25, 0.0, 1.5);
    let mut images = ImageMap::new();
    insert(&mut images, id, noisy(96, 96));

    let width = export_width(&doc);
    assert_eq!(width, 64);
    assert_eq!(doc.ratio.export_size(width), (64, 64));
    let low = ExportSettings {
        width,
        quality: 0,
        format: ExportFormat::Jpeg,
    };
    let mid = ExportSettings {
        width,
        quality: 70,
        format: ExportFormat::Jpeg,
    };
    let full_jpeg = ExportSettings {
        width,
        quality: 100,
        format: ExportFormat::Jpeg,
    };
    let native = ExportSettings {
        width,
        quality: 100,
        format: ExportFormat::Png,
    };
    let low_files = export_canvases(&doc, &images, low).unwrap();
    let mid_files = export_canvases(&doc, &images, mid).unwrap();
    let full_jpeg_files = export_canvases(&doc, &images, full_jpeg).unwrap();
    let native_files = export_canvases(&doc, &images, native).unwrap();

    assert_eq!(low_files.len(), 2);
    assert_eq!(low_files[0].file_name, "01-pudduscroll.jpg");
    assert_eq!(low_files[1].file_name, "02-pudduscroll.jpg");
    assert_eq!(full_jpeg_files[0].file_name, "01-pudduscroll.jpg");
    assert_eq!(native_files[0].file_name, "01-pudduscroll.png");
    assert_eq!(low_files[0].bytes[0], 0xff);
    assert_eq!(low_files[0].bytes[1], 0xd8);
    assert_eq!(full_jpeg_files[0].bytes[0], 0xff);
    assert_eq!(full_jpeg_files[0].bytes[1], 0xd8);
    assert_eq!(&native_files[0].bytes[..8], b"\x89PNG\r\n\x1a\n");
    for file in low_files
        .iter()
        .chain(mid_files.iter())
        .chain(full_jpeg_files.iter())
        .chain(native_files.iter())
    {
        let encoded = image::load_from_memory(&file.bytes).unwrap().to_rgba8();
        assert_eq!(encoded.dimensions(), doc.ratio.export_size(width));
    }

    let low_bytes = estimate_total_bytes(&doc, &images, low).unwrap();
    let mid_bytes = estimate_total_bytes(&doc, &images, mid).unwrap();
    let full_jpeg_bytes = estimate_total_bytes(&doc, &images, full_jpeg).unwrap();
    let native_bytes = estimate_total_bytes(&doc, &images, native).unwrap();
    let low_sum: u64 = low_files.iter().map(|file| file.bytes.len() as u64).sum();
    let full_jpeg_sum: u64 = full_jpeg_files
        .iter()
        .map(|file| file.bytes.len() as u64)
        .sum();
    let native_sum: u64 = native_files
        .iter()
        .map(|file| file.bytes.len() as u64)
        .sum();
    assert_eq!(low_bytes, low_sum);
    assert_eq!(full_jpeg_bytes, full_jpeg_sum);
    assert_eq!(native_bytes, native_sum);
    assert!(low_bytes < mid_bytes);
    assert!(mid_bytes < full_jpeg_bytes);
    assert_eq!(
        mid_files.iter().map(|file| file.bytes.len()).sum::<usize>() as u64,
        mid_bytes
    );

    assert_eq!(jpeg_quality_value(100), 100);
    assert_eq!(
        quality_description(0, ExportFormat::Jpeg),
        format!("JPEG quality {}", jpeg_quality_value(0))
    );
    assert_eq!(
        quality_description(100, ExportFormat::Jpeg),
        "JPEG quality 100"
    );
    assert_eq!(
        quality_description(100, ExportFormat::Png),
        "PNG (native quality)"
    );
    assert!(jpeg_quality_value(0) < jpeg_quality_value(70));
    assert!(jpeg_quality_value(70) < jpeg_quality_value(100));

    let dir = std::env::temp_dir().join(format!("pudduscroll-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_canvases(&dir, "pudduscroll", ExportFormat::Jpeg, &low_files).unwrap();
    assert!(dir.join("01-pudduscroll.jpg").is_file());
    assert!(dir.join("02-pudduscroll.jpg").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_file_names_use_the_carousel_name() {
    assert_eq!(
        canvas_file_name("gemma luce", 0, ExportFormat::Jpeg),
        "01-gemma_luce.jpg"
    );
    assert_eq!(
        canvas_file_name("gemma luce", 1, ExportFormat::Jpeg),
        "02-gemma_luce.jpg"
    );
    assert_eq!(
        canvas_file_name("  Gemma   Luce  ", 0, ExportFormat::Png),
        "01-Gemma_Luce.png"
    );
    assert_eq!(
        canvas_file_name("Sea \"m\"", 0, ExportFormat::Jpeg),
        "01-Sea_m.jpg"
    );
    assert_eq!(
        canvas_file_name("...", 0, ExportFormat::Jpeg),
        "01-pudduscroll.jpg"
    );

    let dir = std::env::temp_dir().join(format!("pudduscroll-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    write_canvases(
        &dir,
        "gemma luce",
        ExportFormat::Jpeg,
        &[EncodedCanvas {
            file_name: "01-pudduscroll.jpg".to_string(),
            bytes: vec![1, 2, 3],
        }],
    )
    .unwrap();
    assert!(dir.join("01-gemma_luce.jpg").is_file());
    assert!(!dir.join("01-pudduscroll.jpg").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_replaces_only_its_own_files() {
    let dir = std::env::temp_dir().join(format!("pudduscroll-overwrite-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("notes.txt"), b"keep").unwrap();
    assert_eq!(
        existing_export_files(&dir, "gemma luce", ExportFormat::Jpeg, 2),
        Vec::<String>::new()
    );

    write_canvases(
        &dir,
        "gemma luce",
        ExportFormat::Jpeg,
        &[
            EncodedCanvas {
                file_name: "ignored".to_string(),
                bytes: b"one".to_vec(),
            },
            EncodedCanvas {
                file_name: "ignored".to_string(),
                bytes: b"two".to_vec(),
            },
        ],
    )
    .unwrap();
    assert_eq!(
        existing_export_files(&dir, "gemma luce", ExportFormat::Jpeg, 2),
        vec![
            "01-gemma_luce.jpg".to_string(),
            "02-gemma_luce.jpg".to_string()
        ]
    );
    assert_eq!(
        existing_export_files(&dir, "gemma luce", ExportFormat::Png, 2),
        Vec::<String>::new()
    );
    assert_eq!(
        existing_export_files(&dir, "other", ExportFormat::Jpeg, 2),
        Vec::<String>::new()
    );

    write_canvases(
        &dir,
        "gemma luce",
        ExportFormat::Jpeg,
        &[EncodedCanvas {
            file_name: "ignored".to_string(),
            bytes: b"replaced".to_vec(),
        }],
    )
    .unwrap();
    assert_eq!(
        std::fs::read(dir.join("01-gemma_luce.jpg")).unwrap(),
        b"replaced"
    );
    assert_eq!(
        std::fs::read(dir.join("02-gemma_luce.jpg")).unwrap(),
        b"two"
    );
    assert_eq!(std::fs::read(dir.join("notes.txt")).unwrap(), b"keep");
    let leftovers = std::fs::read_dir(&dir).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("pudduscroll-old")
    });
    assert!(!leftovers);
    let _ = std::fs::remove_dir_all(&dir);
}
