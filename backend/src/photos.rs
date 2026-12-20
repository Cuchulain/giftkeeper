//! Photo normalisation and storage. Every upload is decoded and re-encoded as JPEG, which
//! drops all metadata (EXIF, GPS, ICC, XMP) by construction.

use std::io::Cursor;
use std::path::PathBuf;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbImage};

use crate::config::Config;
use crate::error::{AppError, AppResult};

pub const MAX_MEGAPIXELS: u64 = 40;
pub const FULL_MAX_SIDE: u32 = 1600;
pub const THUMB_MAX_SIDE: u32 = 400;
const FULL_QUALITY: u8 = 85;
const THUMB_QUALITY: u8 = 80;

pub struct Processed {
    pub full: Vec<u8>,
    pub thumb: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Format by magic bytes only; file name and Content-Type are never trusted.
pub fn detect_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(ImageFormat::Png)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::WebP)
    } else {
        None
    }
}

fn invalid() -> AppError {
    AppError::validation("file", "invalid")
}

fn encode_jpeg(img: &RgbImage, quality: u8) -> AppResult<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality)
        .encode_image(img)
        .map_err(AppError::internal)?;
    Ok(out)
}

/// Flattens transparency onto white and drops the alpha channel.
fn to_rgb(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = u32::from(p[3]);
        let blend = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        out.put_pixel(x, y, image::Rgb([blend(p[0]), blend(p[1]), blend(p[2])]));
    }
    out
}

fn fit(img: &RgbImage, max_side: u32) -> RgbImage {
    let (w, h) = img.dimensions();
    if w <= max_side && h <= max_side {
        return img.clone();
    }
    DynamicImage::ImageRgb8(img.clone())
        .resize(max_side, max_side, FilterType::Lanczos3)
        .to_rgb8()
}

/// Validates, decodes, orients, resizes and re-encodes an upload. CPU-bound: call from a blocking task.
pub fn process(bytes: &[u8]) -> AppResult<Processed> {
    let format = detect_format(bytes).ok_or_else(invalid)?;
    let (w, h) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| invalid())?;
    if u64::from(w) * u64::from(h) > MAX_MEGAPIXELS * 1_000_000 {
        return Err(AppError::validation("file", "out_of_range"));
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| invalid())?;
    let orientation = decoder.orientation().map_err(|_| invalid())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| invalid())?;
    img.apply_orientation(orientation);
    let rgb = fit(&to_rgb(img), FULL_MAX_SIDE);
    let thumb = fit(&rgb, THUMB_MAX_SIDE);
    Ok(Processed {
        full: encode_jpeg(&rgb, FULL_QUALITY)?,
        thumb: encode_jpeg(&thumb, THUMB_QUALITY)?,
        width: rgb.width(),
        height: rgb.height(),
    })
}

pub fn full_path(config: &Config, id: &str) -> PathBuf {
    config.photos_dir().join(format!("{id}.jpg"))
}

pub fn thumb_path(config: &Config, id: &str) -> PathBuf {
    config.photos_dir().join(format!("{id}.thumb.jpg"))
}

async fn write_atomic(path: &PathBuf, bytes: &[u8]) -> AppResult<()> {
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, bytes).await?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

pub async fn store(config: &Config, id: &str, p: &Processed) -> AppResult<()> {
    write_atomic(&full_path(config, id), &p.full).await?;
    write_atomic(&thumb_path(config, id), &p.thumb).await
}

/// Best-effort removal of both renditions.
pub async fn remove_files(config: &Config, id: &str) {
    let _ = tokio::fs::remove_file(full_path(config, id)).await;
    let _ = tokio::fs::remove_file(thumb_path(config, id)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, Rgb, Rgba, RgbaImage};

    fn png_bytes(w: u32, h: u32, alpha: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        if alpha {
            let img = RgbaImage::from_pixel(w, h, Rgba([255, 0, 0, 0]));
            enc.write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
                .unwrap();
        } else {
            let img = RgbImage::from_pixel(w, h, Rgb([10, 20, 30]));
            enc.write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
                .unwrap();
        }
        out
    }

    #[test]
    fn magic_bytes_not_extension() {
        assert_eq!(
            detect_format(&png_bytes(2, 2, false)),
            Some(ImageFormat::Png)
        );
        assert_eq!(detect_format(b"GIF89a....."), None);
        assert_eq!(
            detect_format(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
            None
        );
        assert_eq!(
            detect_format(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageFormat::Jpeg)
        );
    }

    #[test]
    fn resizes_and_outputs_jpeg() {
        let p = process(&png_bytes(3200, 1600, false)).unwrap();
        assert_eq!((p.width, p.height), (1600, 800));
        assert_eq!(&p.full[0..3], &[0xFF, 0xD8, 0xFF]);
        let thumb = image::load_from_memory(&p.thumb).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (400, 200));
    }

    #[test]
    fn small_images_are_not_upscaled_and_alpha_goes_white() {
        let p = process(&png_bytes(20, 10, true)).unwrap();
        assert_eq!((p.width, p.height), (20, 10));
        let img = image::load_from_memory(&p.full).unwrap().to_rgb8();
        let px = img.get_pixel(5, 5);
        assert!(px[0] > 245 && px[1] > 245 && px[2] > 245, "{px:?}");
    }

    #[test]
    fn rejects_garbage_and_huge_dimensions() {
        assert!(process(b"not an image").is_err());
        // 50 megapixels of a single colour compresses to a tiny PNG: caught by the pixel limit.
        let big = png_bytes(10_000, 5_000, false);
        match process(&big) {
            Err(AppError::Validation(f)) => {
                assert_eq!(f.get("file").map(String::as_str), Some("out_of_range"))
            }
            other => panic!("expected out_of_range, got {:?}", other.map(|p| p.width)),
        }
    }
}
