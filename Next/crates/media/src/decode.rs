//! Shared JPEG/PNG entry point. Keep decoding off the caller's thread and bound
//! both the wait and the number of workers that can outlive a timed-out request.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::io::Cursor;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::time::Duration;

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;
const MAX_PIXELS: u64 = 40_000_000;
const ALLOCATION: u64 = 256 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    Invalid,
    Timeout,
    Busy,
}

fn limits(width: u32, height: u32, bytes: u64) -> Result<(), Error> {
    if width > MAX_SIDE
        || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
        || bytes > ALLOCATION
    {
        return Err(Error::TooLarge);
    }
    Ok(())
}

fn read(bytes: &[u8], format: Format, rotation: Option<u16>) -> Result<(DynamicImage, u8), Error> {
    let fmt = match format {
        Format::Png if bytes.ends_with(b"IEND\xaeB\x60\x82") => ImageFormat::Png,
        Format::Jpeg if bytes.ends_with(&[0xff, 0xd9]) => ImageFormat::Jpeg,
        _ => return Err(Error::Invalid),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), fmt);
    let mut budget = Limits::default();
    budget.max_image_width = Some(MAX_SIDE);
    budget.max_image_height = Some(MAX_SIDE);
    budget.max_alloc = Some(ALLOCATION);
    reader.limits(budget);
    let mut decoder = reader.into_decoder().map_err(classify)?;
    let (w, h) = decoder.dimensions();
    limits(w, h, decoder.total_bytes())?;
    let orientation = decoder.orientation().map_err(classify)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(classify)?;
    if let Some(angle) = rotation {
        image = match angle {
            0 => image,
            90 => image.rotate90(),
            180 => image.rotate180(),
            270 => image.rotate270(),
            _ => return Err(Error::Invalid),
        };
    } else {
        image.apply_orientation(orientation);
    }
    Ok((image, orientation.to_exif()))
}

fn classify(err: image::ImageError) -> Error {
    match err {
        image::ImageError::Limits(_) => Error::TooLarge,
        _ => Error::Invalid,
    }
}

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
struct Slot;
impl Drop for Slot {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Relaxed);
    }
}

fn bounded<T: Send + 'static>(
    timeout: Duration,
    job: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    ACTIVE
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            (n < 4).then_some(n + 1)
        })
        .map_err(|_| Error::Busy)?;
    let slot = Slot;
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("image-decode".into())
        .spawn(move || {
            let result = job();
            drop(slot);
            let _ = sender.send(result);
        })
        .map_err(|_| Error::Busy)?;
    receiver.recv_timeout(timeout).map_err(|err| match err {
        mpsc::RecvTimeoutError::Disconnected => Error::Invalid,
        mpsc::RecvTimeoutError::Timeout => Error::Timeout,
    })?
}

pub fn decode(bytes: Arc<[u8]>, format: Format) -> Result<DynamicImage, Error> {
    oriented(bytes, format).map(|(image, _)| image)
}

pub fn oriented(bytes: Arc<[u8]>, format: Format) -> Result<(DynamicImage, u8), Error> {
    with_rotation(bytes, format, None)
}
/// Classic's stored rotation already includes the EXIF rotation.
pub fn with_rotation(
    bytes: Arc<[u8]>,
    format: Format,
    rotation: Option<u16>,
) -> Result<(DynamicImage, u8), Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    bounded(TIMEOUT, move || read(&bytes, format, rotation))
}

pub fn format(bytes: &[u8]) -> Result<Format, Error> {
    match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => Ok(Format::Png),
        Ok(ImageFormat::Jpeg) => Ok(Format::Jpeg),
        _ => Err(Error::Invalid),
    }
}

/// Encode only the decoded pixels. Neither EXIF nor text chunks are copied.
pub fn png(image: &DynamicImage) -> Result<Vec<u8>, Error> {
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, ImageFormat::Png)
        .map_err(classify)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_codecs_decode_pixels_and_reject_truncation_or_mismatched_extensions() {
        for (f, codec, wrong) in [
            (Format::Png, ImageFormat::Png, Format::Jpeg),
            (Format::Jpeg, ImageFormat::Jpeg, Format::Png),
        ] {
            let mut out = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(5, 4)
                .write_to(&mut out, codec)
                .unwrap();
            let mut bytes = out.into_inner();
            assert_eq!(decode(bytes.clone().into(), f).unwrap().width(), 5);
            assert!(decode(bytes.clone().into(), wrong).is_err());
            bytes.pop();
            assert!(decode(bytes.into(), f).is_err());
        }
    }
    #[test]
    fn reject_excessive_dimensions_pixels_memory_and_time() {
        assert_eq!(limits(MAX_SIDE + 1, 1, 1), Err(Error::TooLarge));
        assert_eq!(limits(10000, 10000, 1), Err(Error::TooLarge));
        assert_eq!(limits(1, 1, ALLOCATION + 1), Err(Error::TooLarge));
        let (send, recv) = mpsc::channel();
        assert_eq!(
            bounded(Duration::from_millis(5), move || {
                let _ = recv.recv();
                Ok(())
            }),
            Err(Error::Timeout)
        );
        send.send(()).unwrap();
    }
}
