use std::io::{Cursor, Read, Write as IoWrite};

use super::codec::{package_text, parse_library};
use super::package::load_carousel_photos;
use super::*;

#[test]
fn library_roundtrip_keeps_template_and_carousel_apart() {
    let root =
        std::env::temp_dir().join(format!("pudduscroll-library-test-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&root);
    let mut library = Library::empty();
    let cover = sample_blob("dune.png");
    let id = library.create_template("Sea \"m\"".to_string(), AspectRatio::FOUR_FIVE, cover);
    let _frame = {
        let template = library
            .templates
            .iter_mut()
            .find(|template| template.id == id)
            .unwrap();
        template.layout.add_canvas();
        let frame = template.layout.add_frame(0);
        template.layout.set_frame_rect(frame, 0.0, 0.0, 2.0, 1.0);
        frame
    };
    let carousel_id = library.instantiate(id).unwrap();
    library.set_photo(carousel_id, FrameId(1), sample_blob("night.jpg"));
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_pan(FrameId(1), 0.2, 0.7);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_rotation(FrameId(1), 0.4);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .frame_mut(FrameId(1))
        .unwrap()
        .photo
        .as_mut()
        .unwrap()
        .zoom = 2.0;
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_border(FrameId(1), 0.35);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_border_color(FrameId(1), [12, 34, 56, 255]);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_frame_rotation(FrameId(1), 0.3);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .flip_photo(FrameId(1), pudduscroll_core::Flip::Horizontal);
    library.store_to(&root).unwrap();
    library
        .templates
        .iter_mut()
        .find(|template| template.id == id)
        .unwrap()
        .layout
        .set_frame_rect(FrameId(1), 0.25, 0.25, 0.5, 0.5);
    library.store_to(&root).unwrap();
    let loaded = Library::load_from(&root).unwrap();
    assert_eq!(loaded.templates.len(), 1);
    assert_eq!(loaded.carousels.len(), 1);
    assert_eq!(loaded.templates[0].name, "Sea \"m\"");
    assert_eq!(loaded.templates[0].layout.canvas_count, 2);
    assert_eq!(loaded.templates[0].layout.frames.len(), 1);
    let template_frame = &loaded.templates[0].layout.frames[0];
    assert!(template_frame.photo.is_none());
    assert!((template_frame.w - 0.5).abs() < 1e-4);
    let mut carousel = loaded.carousels.into_iter().next().unwrap();
    assert_eq!(carousel.name, "Sea \"m\"");
    assert!(carousel.photos.is_empty());
    assert_eq!(carousel.disk.len(), 1);
    let frame_id = carousel.layout.frames[0].id;
    let frame = &carousel.layout.frames[0];
    assert!((frame.w - 2.0).abs() < 1e-4);
    let photo = frame.photo.as_ref().unwrap();
    assert_eq!(photo.name, "night.jpg");
    assert!((photo.pan_x - 0.8).abs() < 1e-4);
    assert!((photo.pan_y - 0.7).abs() < 1e-4);
    assert!((photo.rotation + 0.4).abs() < 1e-4);
    assert!((photo.zoom - 2.0).abs() < 1e-4);
    assert!(photo.flip_x);
    assert!(!photo.flip_y);
    assert!((frame.border - 0.35).abs() < 1e-4);
    assert_eq!(frame.border_color, [12, 34, 56, 255]);
    assert!((frame.rotation - 0.3).abs() < 1e-4);
    assert!(template_frame.rotation.abs() < 1e-4);
    load_carousel_photos(&mut carousel, &root).unwrap();
    assert!(carousel.photos.contains_key(&frame_id));
    assert!(carousel.photos[&frame_id].source.is_none());
    let _ = crate::disk::remove_dir_all(&root);
}

#[test]
fn duplicate_carousel_copies_layout_and_photos() {
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let frame = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .add_frame(0);
    library.set_photo(carousel_id, frame, sample_blob("night.jpg"));
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_pan(frame, 0.2, 0.7);
    let copy_id = library.duplicate_carousel(carousel_id).unwrap();
    assert_ne!(copy_id, carousel_id);
    assert_eq!(library.carousels[1].id, copy_id);
    assert_eq!(library.carousels[1].name, "Sea copy");
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_pan(frame, 0.9, 0.1);
    library.clear_photo(carousel_id, frame);
    let copy = library
        .carousels
        .iter()
        .find(|carousel| carousel.id == copy_id)
        .unwrap();
    let photo = copy.layout.frame(frame).unwrap().photo.as_ref().unwrap();
    assert!((photo.pan_x - 0.2).abs() < 1e-4);
    assert!((photo.pan_y - 0.7).abs() < 1e-4);
    assert!(copy.photos.contains_key(&frame));
    assert!(library.duplicate_carousel(99).is_none());
}

#[test]
fn template_from_carousel_keeps_frames_without_photos() {
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let frame = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .add_frame(0);
    library.set_photo(carousel_id, frame, sample_blob("night.jpg"));
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .name = "Parade".to_string();
    let made = library.template_from_carousel(carousel_id).unwrap();
    let template = library
        .templates
        .iter()
        .find(|template| template.id == made)
        .unwrap();
    assert_eq!(template.name, "Parade");
    assert!(template.layout.frame(frame).unwrap().photo.is_none());
    assert!(
        library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .unwrap()
            .layout
            .frame(frame)
            .unwrap()
            .photo
            .is_some()
    );
    assert!(library.template_from_carousel(99).is_none());
}

#[test]
fn snapshot_roundtrip_create_apply_and_persist() {
    let root =
        std::env::temp_dir().join(format!("pudduscroll-snapshot-test-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&root);
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let frame = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .add_frame(0);
    library.set_photo(carousel_id, frame, sample_blob("night.jpg"));
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_pan(frame, 0.2, 0.7);
    let snap_id = library
        .create_snapshot(carousel_id, "04/11/2026 16:01:53")
        .unwrap();
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .set_pan(frame, 0.9, 0.1);
    assert!(library.apply_snapshot(carousel_id, snap_id));
    let pan = library
        .carousels
        .iter()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .frame(frame)
        .unwrap()
        .photo
        .as_ref()
        .unwrap()
        .pan_x;
    assert!((pan - 0.2).abs() < 1e-4);
    library.store_to(&root).unwrap();
    let loaded = Library::load_from(&root).unwrap();
    let carousel = loaded
        .carousels
        .iter()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap();
    assert_eq!(carousel.snapshots.len(), 1);
    assert_eq!(carousel.snapshots[0].name, "04/11/2026 16:01:53");
    assert_eq!(carousel.snapshots[0].disk.len(), 1);
    let ext = &carousel.snapshots[0].disk[&frame].ext;
    let keep = referenced_image_names(&loaded);
    assert!(keep.contains(&format!("c{carousel_id}-s{snap_id}-f{}.{ext}", frame.0)));
    assert!(library.delete_snapshot(carousel_id, snap_id));
    assert!(
        library
            .carousels
            .iter()
            .find(|carousel| carousel.id == carousel_id)
            .unwrap()
            .snapshots
            .is_empty()
    );
    let _ = crate::disk::remove_dir_all(&root);
}

#[test]
fn carousel_cover_roundtrip_keeps_photos_lazy() {
    let root = std::env::temp_dir().join(format!("pudduscroll-cover-test-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&root);
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let frame = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .add_frame(0);
    library.set_photo(carousel_id, frame, sample_blob("night.jpg"));
    let cover = sample_blob("cover.png");
    let cover_bytes = cover.read_bytes().unwrap();
    library.set_cover(carousel_id, cover);
    library.store_to(&root).unwrap();
    library.clear_photos(carousel_id);
    library.store_to(&root).unwrap();
    let loaded = Library::load_from(&root).unwrap();
    let carousel = &loaded.carousels[0];
    assert!(carousel.photos.is_empty());
    assert_eq!(carousel.disk.len(), 1);
    assert!(carousel.cover.is_some());
    assert_eq!(
        carousel.cover.as_ref().unwrap().read_bytes().unwrap(),
        cover_bytes
    );
    let mut carousel = loaded.carousels.into_iter().next().unwrap();
    load_carousel_photos(&mut carousel, &root).unwrap();
    assert!(carousel.photos.contains_key(&frame));
    let _ = crate::disk::remove_dir_all(&root);
}

#[test]
fn carousel_grid_squares_stay_on_that_carousel() {
    let root = std::env::temp_dir().join(format!("pudduscroll-grid-test-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&root);
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let first = library.instantiate(template_id).unwrap();
    let second = library.instantiate(template_id).unwrap();
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == first)
        .unwrap()
        .grid_cells = 5;
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == second)
        .unwrap()
        .grid_cells = 12;
    let copy = library.duplicate_carousel(first).unwrap();
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == first)
        .unwrap()
        .grid_cells = 3;
    assert_eq!(
        library
            .carousels
            .iter()
            .find(|carousel| carousel.id == copy)
            .unwrap()
            .grid_cells,
        5
    );
    assert_eq!(
        library
            .carousels
            .iter()
            .find(|carousel| carousel.id == second)
            .unwrap()
            .grid_cells,
        12
    );
    library.store_to(&root).unwrap();
    let loaded = Library::load_from(&root).unwrap();
    assert_eq!(loaded.carousels[0].grid_cells, 3);
    assert_eq!(loaded.carousels[1].grid_cells, 5);
    assert_eq!(loaded.carousels[2].grid_cells, 12);
    let legacy = "\
pudduscroll 1
next 2
carousel 1
name \"Old\"
ratio 4 5
canvases 1
";
    let parsed = parse_library(legacy, Path::new(".")).unwrap();
    assert_eq!(parsed.carousels[0].grid_cells, DEFAULT_GRID_CELLS);
    let wide = "\
pudduscroll 1
next 2
carousel 1
name \"Wide\"
ratio 4 5
canvases 1
squares 99
";
    let parsed = parse_library(wide, Path::new(".")).unwrap();
    assert_eq!(parsed.carousels[0].grid_cells, MAX_GRID_CELLS);
    let upright = "\
pudduscroll 1
next 2
carousel 1
name \"Plain\"
ratio 1 1
canvases 1
frame 1 0.000000 0.000000 1.000000 1.000000 0 0.000000 255 255 255
";
    let parsed = parse_library(upright, Path::new(".")).unwrap();
    assert!(parsed.carousels[0].layout.frames[0].rotation.abs() < 1e-4);
    let turned = "\
pudduscroll 1
next 2
carousel 1
name \"Turned\"
ratio 1 1
canvases 1
frame 1 0.100000 0.200000 0.500000 0.400000 0 0.000000 255 255 255 0.300000
";
    let parsed = parse_library(turned, Path::new(".")).unwrap();
    assert!((parsed.carousels[0].layout.frames[0].rotation - 0.3).abs() < 1e-4);
    let _ = crate::disk::remove_dir_all(&root);
}

fn sample_blob(name: &str) -> Blob {
    let image = RgbaImage::from_pixel(8, 6, image::Rgba([20, 30, 40, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    let proxy = Arc::new(image);
    Blob {
        name: name.to_string(),
        ext: "png".to_string(),
        bytes: BlobBytes::InMemory(Arc::from(bytes)),
        width: proxy.width(),
        height: proxy.height(),
        proxy: Some(Arc::clone(&proxy)),
        thumb: proxy,
        source: None,
        uid: next_blob_uid(),
    }
}

#[test]
fn share_zip_roundtrip_keeps_frames_photos_and_source() {
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let layout = &mut library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout;
    layout.set_ratio(AspectRatio::SQUARE);
    layout.add_canvas();
    let linked_frame = layout.add_frame(0);
    layout.set_frame_rect(linked_frame, 0.15, 0.2, 1.4, 0.7);
    let empty_frame = layout.add_frame(0);
    layout.set_frame_rect(empty_frame, 1.1, 0.1, 0.6, 0.5);
    let disk_frame = layout.add_frame(0);
    layout.set_frame_rect(disk_frame, 0.4, 0.35, 0.8, 0.45);
    library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .grid_cells = 9;
    let mut linked = sample_blob("night.png");
    linked.source = Some("https://cdn.example.com/night.png?v=1".to_string());
    library.set_photo(carousel_id, linked_frame, linked);
    library.set_photo(carousel_id, disk_frame, sample_blob("day.png"));
    let carousel = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap();
    carousel.name = "Harbor \"east\"".to_string();
    carousel.layout.set_border(linked_frame, 0.2);
    carousel
        .layout
        .set_border_color(linked_frame, [9, 8, 7, 255]);
    carousel.layout.set_pan(linked_frame, 0.25, 0.8);
    carousel.layout.set_rotation(disk_frame, 0.6);
    carousel
        .layout
        .frame_mut(disk_frame)
        .unwrap()
        .photo
        .as_mut()
        .unwrap()
        .zoom = 1.5;
    let original_bytes = carousel.photos[&linked_frame].read_bytes().unwrap();
    let disk_bytes = carousel.photos[&disk_frame].read_bytes().unwrap();
    let packaged = carousel_package(carousel).unwrap();

    let mut home = Library::empty();
    let home_template = home.create_template(
        "Kept".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let kept = home.instantiate(home_template).unwrap();
    assert_eq!(kept, carousel_id);
    let imported = read_carousel_package(&packaged).unwrap();
    let new_id = home.import_carousel(imported);
    assert_ne!(new_id, kept);
    assert_eq!(home.carousels.len(), 2);
    let carousel = home
        .carousels
        .iter()
        .find(|carousel| carousel.id == new_id)
        .unwrap();
    assert_eq!(carousel.name, "Harbor \"east\"");
    assert_eq!(carousel.layout.ratio, AspectRatio::SQUARE);
    assert_eq!(carousel.layout.canvas_count, 2);
    assert_eq!(carousel.grid_cells, 9);
    assert_eq!(carousel.layout.frames.len(), 3);
    assert!(carousel.layout.frame(empty_frame).unwrap().photo.is_none());
    assert!(!carousel.photos.contains_key(&empty_frame));
    let linked_photo = carousel
        .layout
        .frame(linked_frame)
        .unwrap()
        .photo
        .as_ref()
        .unwrap();
    assert_eq!(linked_photo.name, "night.png");
    assert!((linked_photo.pan_x - 0.25).abs() < 1e-4);
    assert!((linked_photo.pan_y - 0.8).abs() < 1e-4);
    let linked_frame_rect = carousel.layout.frame(linked_frame).unwrap();
    assert!((linked_frame_rect.x - 0.15).abs() < 1e-4);
    assert!((linked_frame_rect.w - 1.4).abs() < 1e-4);
    assert!((linked_frame_rect.border - 0.2).abs() < 1e-4);
    assert_eq!(linked_frame_rect.border_color, [9, 8, 7, 255]);
    assert_eq!(
        carousel.photos[&linked_frame].source.as_deref(),
        Some("https://cdn.example.com/night.png?v=1")
    );
    assert_eq!(
        carousel.photos[&linked_frame].read_bytes().unwrap(),
        original_bytes
    );
    let disk_photo = carousel
        .layout
        .frame(disk_frame)
        .unwrap()
        .photo
        .as_ref()
        .unwrap();
    assert!((disk_photo.rotation - 0.6).abs() < 1e-4);
    assert!((disk_photo.zoom - 1.5).abs() < 1e-4);
    assert!(carousel.photos[&disk_frame].source.is_none());
    assert_eq!(
        carousel.photos[&disk_frame].read_bytes().unwrap(),
        disk_bytes
    );
    assert_eq!(
        home.carousels
            .iter()
            .find(|carousel| carousel.id == kept)
            .unwrap()
            .photos
            .len(),
        0
    );
}

#[test]
fn share_zip_rejects_a_library_a_missing_photo_and_a_path_escape() {
    let mut library = Library::empty();
    let template_id = library.create_template(
        "Sea".to_string(),
        AspectRatio::FOUR_FIVE,
        sample_blob("dune.png"),
    );
    let carousel_id = library.instantiate(template_id).unwrap();
    let frame = library
        .carousels
        .iter_mut()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap()
        .layout
        .add_frame(0);
    library.set_photo(carousel_id, frame, sample_blob("night.png"));
    let carousel = library
        .carousels
        .iter()
        .find(|carousel| carousel.id == carousel_id)
        .unwrap();
    let packed = carousel_package(carousel).unwrap();
    let text = package_text(carousel);
    assert!(read_carousel_package(&zip_bytes(&[("library.txt", text.as_bytes())])).is_err());
    assert!(
        read_carousel_package(&zip_bytes(&[(
            "library.txt",
            b"pudduscroll 1\nnext 2\ntemplate 1\ncarousel 2\n"
        )]))
        .is_err()
    );
    assert!(
        read_carousel_package(&zip_bytes(&[(
            "library.txt",
            b"pudduscroll 1\nnext 3\ncarousel 1\ncarousel 2\n"
        )]))
        .is_err()
    );
    assert!(
        read_carousel_package(&zip_bytes(&[
            ("library.txt", text.as_bytes()),
            ("../secret.txt", b"no"),
        ]))
        .is_err()
    );
    assert!(
        read_carousel_package(&zip_bytes(&[
            ("library.txt", text.as_bytes()),
            ("notes.txt", b"no"),
        ]))
        .is_err()
    );
    let mut extra = Vec::new();
    let mut archive = zip::ZipArchive::new(Cursor::new(packed)).unwrap();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_string();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        extra.push((name, bytes));
    }
    extra.push((
        "images/c9-f9.png".to_string(),
        sample_blob("day.png").read_bytes().unwrap().to_vec(),
    ));
    let extra = zip_owned(&extra);
    assert!(read_carousel_package(&extra).is_err());
}

#[test]
fn linked_image_rejects_a_page_and_a_bad_url() {
    let photo = sample_blob("photo.png");
    let linked = linked_image(
        "https://example.com/photo.png",
        photo.read_bytes().unwrap().as_ref().to_vec(),
    )
    .unwrap();
    assert_eq!(
        linked.source.as_deref(),
        Some("https://example.com/photo.png")
    );
    assert_eq!(linked.ext, "png");
    assert_eq!(linked.read_bytes().unwrap(), photo.read_bytes().unwrap());
    assert!(
        linked_image(
            "ftp://example.com/a.png",
            photo.read_bytes().unwrap().as_ref().to_vec()
        )
        .is_err()
    );
    assert!(direct_image_url("javascript:alert(1)").is_err());
    assert!(direct_image_url("https:///missing-host/a.png").is_err());
    assert!(linked_image("https://example.com/a.png", b"<html></html>".to_vec()).is_err());
}

#[test]
fn touch_carousel_moves_it_to_the_end() {
    let mut library = Library::empty();
    let first = library.create_carousel();
    let second = library.create_carousel();
    let third = library.create_carousel();
    assert_eq!(
        library
            .carousels
            .iter()
            .map(|carousel| carousel.id)
            .collect::<Vec<_>>(),
        vec![first, second, third]
    );
    library.touch_carousel(first);
    assert_eq!(
        library
            .carousels
            .iter()
            .map(|carousel| carousel.id)
            .collect::<Vec<_>>(),
        vec![second, third, first]
    );
}

#[test]
fn create_carousel_starts_blank_at_four_five() {
    let mut library = Library::empty();
    let id = library.create_carousel();
    let carousel = library
        .carousels
        .iter()
        .find(|carousel| carousel.id == id)
        .unwrap();
    assert_eq!(carousel.name, "Carousel");
    assert!(carousel.photos.is_empty());
    assert_eq!(carousel.layout.ratio, AspectRatio::FOUR_FIVE);
    assert_eq!(carousel.layout.canvas_count, 1);
    assert_eq!(carousel.layout.frames.len(), 1);
    assert!(carousel.layout.frames[0].photo.is_none());
    let second = library.create_carousel();
    let name = library
        .carousels
        .iter()
        .find(|carousel| carousel.id == second)
        .unwrap()
        .name
        .clone();
    assert_eq!(name, "Carousel 2");
}

#[test]
fn pasted_image_keeps_pixels_without_a_source() {
    let rgba = [10, 20, 30, 255, 40, 50, 60, 255];
    let blob = pasted_image(2, 1, &rgba).unwrap();
    assert!(blob.source.is_none());
    assert_eq!(blob.name, "Pasted.png");
    assert_eq!(blob.ext, "png");
    assert_eq!(blob.width, 2);
    assert_eq!(blob.height, 1);
    let decoded = image::load_from_memory(blob.read_bytes().unwrap().as_ref())
        .unwrap()
        .to_rgba8();
    assert_eq!(decoded.as_raw(), &rgba);
    assert!(pasted_image(2, 1, &[0, 0, 0, 255]).is_err());
    assert!(pasted_image(0, 1, &[]).is_err());
}

#[test]
fn tray_photo_placed_on_frame_deduplicates_disk_file() {
    let dir = std::env::temp_dir().join(format!("pudduscroll-tray-dedup-{}", std::process::id()));
    let _ = crate::disk::remove_dir_all(&dir);
    let images = dir.join("images");
    crate::disk::create_dir_all(&images).unwrap();

    let mut library = Library::empty();
    let carousel_id = library.create_carousel();
    let frame_id = library.carousels[0].layout.frames[0].id;
    let tray_file = DiskScope::carousel(carousel_id).library_file(1, "png");
    let tray_path = images.join(&tray_file);
    let seed = sample_blob("tray.png");
    crate::disk::write(&tray_path, seed.read_bytes().unwrap().as_ref()).unwrap();

    library.carousels[0].library_photos.push(LibraryPhoto {
        id: 1,
        name: "tray.png".to_string(),
        ext: "png".to_string(),
        width: seed.width,
        height: seed.height,
        source: None,
    });
    library.carousels[0].next_photo_id = 2;

    let loaded = load_blob(&tray_path).unwrap();
    library.set_photo(carousel_id, frame_id, loaded);

    assert_eq!(
        library.carousels[0].disk[&frame_id].file.as_deref(),
        Some(tray_file.as_str())
    );
    library.store_to(&dir).unwrap();

    let dup_file = images.join(DiskScope::carousel(carousel_id).photo_file(frame_id, "png"));
    assert!(tray_path.is_file());
    assert!(!dup_file.exists());

    let reloaded = Library::load_from(&dir).unwrap();
    assert_eq!(
        reloaded.carousels[0].disk[&frame_id].file.as_deref(),
        Some(tray_file.as_str())
    );

    // Removing the tray item must keep the shared file alive while the frame still references it.
    let ids: HashSet<u64> = [1].into_iter().collect();
    assert!(library.remove_library_photos(carousel_id, &ids));
    library.store_to(&dir).unwrap();
    assert!(tray_path.is_file());

    let _ = crate::disk::remove_dir_all(&dir);
}

fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
    let owned: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, bytes)| ((*name).to_string(), bytes.to_vec()))
        .collect();
    zip_owned(&owned)
}

fn zip_owned(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        writer.start_file(name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
