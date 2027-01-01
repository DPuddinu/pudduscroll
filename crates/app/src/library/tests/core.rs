use std::path::Path;

use pudduscroll_core::AspectRatio;

use super::sample_blob;
use crate::library::codec::parse_library;
use crate::library::{DEFAULT_GRID_CELLS, Library, MAX_GRID_CELLS};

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
