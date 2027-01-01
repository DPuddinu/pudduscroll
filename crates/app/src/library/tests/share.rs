use std::io::{Cursor, Read, Write as IoWrite};

use pudduscroll_core::AspectRatio;

use super::sample_blob;
use crate::library::codec::package_text;
use crate::library::{
    Library, carousel_package, direct_image_url, linked_image, pasted_image, read_carousel_package,
};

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
