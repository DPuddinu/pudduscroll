use std::collections::HashSet;

use pudduscroll_core::{AspectRatio, FrameId};

use super::sample_blob;
use crate::library::package::load_carousel_photos;
use crate::library::{DiskScope, Library, LibraryPhoto, load_blob, referenced_image_names};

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
