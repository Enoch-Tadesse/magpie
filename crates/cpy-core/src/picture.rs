use std::io::Cursor;

use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};

use crate::Result;

/// Longest edge of a thumbnail: the panel's card width at 2x scaling.
const THUMBNAIL_EDGE: u32 = 640;
const MAX_EDGE: u32 = 16_384;
const MAX_DECODED_BYTES: u64 = 512 * 1024 * 1024;

/// Pixel size of a copied image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureInfo {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// A copied image, normalised to PNG, with a small version for display.
pub(crate) struct Picture {
    pub info: PictureInfo,
    pub png: Vec<u8>,
    pub thumbnail: Vec<u8>,
}

impl Picture {
    /// Decodes `data`, refusing images whose decoded size would be excessive.
    pub fn decode(data: Vec<u8>) -> Result<Self> {
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_EDGE);
        limits.max_image_height = Some(MAX_EDGE);
        limits.max_alloc = Some(MAX_DECODED_BYTES);

        let mut reader = ImageReader::new(Cursor::new(&data))
            .with_guessed_format()
            .map_err(image::ImageError::IoError)?;
        reader.limits(limits);
        let format = reader.format();
        let image = reader.decode()?;

        let info = PictureInfo { width: image.width(), height: image.height() };
        let small = info.width <= THUMBNAIL_EDGE && info.height <= THUMBNAIL_EDGE;
        let thumbnail = if small {
            encode_png(&image)?
        } else {
            encode_png(&image.thumbnail(THUMBNAIL_EDGE, THUMBNAIL_EDGE))?
        };
        let png = if format == Some(ImageFormat::Png) { data } else { encode_png(&image)? };
        Ok(Self { info, png, thumbnail })
    }
}

fn encode_png(image: &DynamicImage) -> Result<Vec<u8>> {
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png)?;
    Ok(png.into_inner())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut data = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height).write_to(&mut data, format).unwrap();
        data.into_inner()
    }

    #[test]
    fn keeps_png_bytes_untouched() {
        let png = encoded(20, 10, ImageFormat::Png);
        let picture = Picture::decode(png.clone()).unwrap();
        assert_eq!(picture.png, png);
        assert_eq!(picture.info, PictureInfo { width: 20, height: 10 });
    }

    #[test]
    fn converts_other_formats_to_png() {
        let picture = Picture::decode(encoded(20, 10, ImageFormat::Bmp)).unwrap();
        assert_eq!(image::guess_format(&picture.png).unwrap(), ImageFormat::Png);
    }

    #[test]
    fn scales_thumbnails_down_keeping_proportions() {
        let picture = Picture::decode(encoded(1280, 320, ImageFormat::Png)).unwrap();
        let thumbnail = image::load_from_memory(&picture.thumbnail).unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (640, 160));
    }

    #[test]
    fn rejects_data_that_is_not_an_image() {
        assert!(Picture::decode(b"not an image".to_vec()).is_err());
    }
}
