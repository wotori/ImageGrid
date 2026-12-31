//! Pixel-only previews use the same orientation and decode limits as delivery.
use crate::decode::{self, Error};
use std::sync::Arc;

pub struct Thumbnail {
    pub orientation: u8,
    pub png: Vec<u8>,
}
pub fn render(bytes: Arc<[u8]>, side: u32) -> Result<Thumbnail, Error> {
    render_rotated(bytes, side, None)
}
pub fn render_rotated(
    bytes: Arc<[u8]>,
    side: u32,
    rotation: Option<u16>,
) -> Result<Thumbnail, Error> {
    if !(32..=512).contains(&side) {
        return Err(Error::TooLarge);
    }
    let format = decode::format(&bytes)?;
    let (image, orientation) = decode::with_rotation(bytes, format, rotation)?;
    let reduced = if image.width() > side || image.height() > side {
        image.thumbnail(side, side)
    } else {
        image
    };
    Ok(Thumbnail {
        orientation,
        png: decode::png(&reduced)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, ImageReader};
    use std::io::Cursor;
    #[test]
    fn eight_exif_orientations_match_independent_pixel_orders() {
        // Inject a little-endian EXIF IFD into one JPEG. Compare the exact
        // decoded pixels rather than relying on lossy color estimates.
        let mut image = DynamicImage::new_rgb8(3, 2);
        for (i, pixel) in image.as_mut_rgb8().unwrap().pixels_mut().enumerate() {
            *pixel = image::Rgb([i as u8 * 45; 3]);
        }
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, ImageFormat::Jpeg).unwrap();
        let data = out.into_inner();
        let base = image::load_from_memory(&data).unwrap().to_rgb8();
        let orders = [
            [0, 1, 2, 3, 4, 5],
            [2, 1, 0, 5, 4, 3],
            [5, 4, 3, 2, 1, 0],
            [3, 4, 5, 0, 1, 2],
            [0, 3, 1, 4, 2, 5],
            [3, 0, 4, 1, 5, 2],
            [5, 2, 4, 1, 3, 0],
            [2, 5, 1, 4, 0, 3],
        ];
        for (index, order) in orders.iter().enumerate() {
            let code = index as u8 + 1;
            let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
            jpeg.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
            jpeg.extend([code, 0, 0, 0, 0, 0, 0, 0]);
            jpeg.extend(&data[2..]);
            let thumb = render(jpeg.into(), 128).unwrap();
            assert_eq!(thumb.orientation, code);
            let pixels = ImageReader::new(Cursor::new(thumb.png))
                .with_guessed_format()
                .unwrap()
                .decode()
                .unwrap()
                .to_rgb8();
            assert_eq!(pixels.dimensions(), if code < 5 { (3, 2) } else { (2, 3) });
            for (p, n) in pixels.pixels().zip(order) {
                assert_eq!(p, base.get_pixel(n % 3, n / 3), "orientation {code}");
            }
        }
    }
}
