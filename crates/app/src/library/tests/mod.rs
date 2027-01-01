mod core;
mod persistence;
mod share;

use std::io::Cursor;
use std::sync::Arc;

use image::RgbaImage;

use crate::library::{Blob, BlobBytes, next_blob_uid};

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
