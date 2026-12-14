//! Image compression pipeline (`docs/TRD.md` 6.9) built from proven
//! libraries only: `image` (validate + decode + EXIF orientation),
//! `fast_image_resize` (Lanczos3, downscale only), `webp` (libwebp). Runs
//! on the blocking pool behind a semaphore of one so it never competes with
//! students taking an exam, with a 10 second budget per image. The original
//! bytes are never stored.

use std::{io::Cursor, sync::Arc, time::Duration};

use fast_image_resize::{FilterType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::sync::Semaphore;

use crate::figure_raster;

pub const MAX_PIXELS: u64 = 40_000_000;
pub const LOGO_MAX_PX: u32 = 512;
pub const FAVICON_SIZES: [u32; 2] = [32, 192];
pub const LOGIN_BG_MAX_PX: u32 = 1920;
pub const QUESTION_FULL_MAX_PX: u32 = 1600;
pub const QUESTION_THUMB_MAX_PX: u32 = 400;
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// `full` above this size is re-encoded once at quality 70 (`docs/TRD.md` 6.9).
pub const QUESTION_FULL_TARGET_BYTES: usize = 300 * 1024;

#[derive(Debug, Error)]
pub enum ImageProcessError {
    #[error("Format harus JPG, PNG, atau WebP")]
    UnsupportedFormat,
    #[error("Maksimal {0} MB")]
    TooLarge(u64),
    #[error("Gambar terlalu besar (maks 40 megapiksel)")]
    TooManyPixels,
    #[error("Gambar tidak bisa dibaca")]
    Decode,
    #[error("Kompresi gambar melebihi batas waktu")]
    Timeout,
    /// A diagram written by the AI that could not be turned into a picture
    /// (S20). Never shown to a user: the question is dropped instead.
    #[error("Diagram tidak bisa dirender")]
    Render,
    #[error("Kompresi gambar gagal: {0}")]
    Internal(String),
}

impl ImageProcessError {
    /// `true` for errors caused by the upload itself (422), `false` for
    /// server-side failures (500).
    pub fn is_client_error(&self) -> bool {
        !matches!(self, Self::Internal(_) | Self::Timeout)
    }
}

/// Output for the school logo: WebP lossless + two PNG favicons.
#[derive(Debug, Clone)]
pub struct ProcessedLogo {
    pub logo_webp: Vec<u8>,
    pub favicon_32_png: Vec<u8>,
    pub favicon_192_png: Vec<u8>,
    /// SHA-256 (hex) of `logo_webp`, used as the storage key.
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct ProcessedImage {
    pub webp: Vec<u8>,
    pub sha256: String,
}

/// Output for question/option images: `full` ≤ 1600 px + `thumb` 400 px.
#[derive(Debug, Clone)]
pub struct ProcessedQuestionImage {
    pub full_webp: Vec<u8>,
    pub thumb_webp: Vec<u8>,
    /// Dimensions of `full_webp`.
    pub width: u32,
    pub height: u32,
    /// SHA-256 (hex) of `full_webp`, used as the storage key.
    pub sha256: String,
}

#[derive(Clone)]
pub struct ImageProcessor {
    permits: Arc<Semaphore>,
    max_bytes: u64,
    timeout: Duration,
}

impl ImageProcessor {
    pub fn new(max_bytes: u64) -> Self {
        Self::with_timeout(max_bytes, TIMEOUT)
    }

    /// Same pipeline with another time budget; tests running many processes
    /// in parallel use a longer one than the 10 s production guard.
    pub fn with_timeout(max_bytes: u64, timeout: Duration) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(1)),
            max_bytes,
            timeout,
        }
    }

    pub async fn process_logo(&self, bytes: Vec<u8>) -> Result<ProcessedLogo, ImageProcessError> {
        self.run(bytes, |img| {
            let logo = downscale(&img, LOGO_MAX_PX)?;
            let logo_webp = encode_webp_lossless(&logo)?;
            let favicon_32_png = encode_png(&downscale(&logo, FAVICON_SIZES[0])?)?;
            let favicon_192_png = encode_png(&downscale(&logo, FAVICON_SIZES[1])?)?;
            Ok(ProcessedLogo {
                sha256: sha256_hex(&logo_webp),
                logo_webp,
                favicon_32_png,
                favicon_192_png,
            })
        })
        .await
    }

    pub async fn process_login_background(
        &self,
        bytes: Vec<u8>,
    ) -> Result<ProcessedImage, ImageProcessError> {
        self.run(bytes, |img| {
            let resized = downscale(&img, LOGIN_BG_MAX_PX)?;
            let webp = encode_webp_lossy(&resized, 75.0)?;
            Ok(ProcessedImage {
                sha256: sha256_hex(&webp),
                webp,
            })
        })
        .await
    }

    /// Question/option image: WebP lossy q80 (q70 when the first pass is
    /// above 300 KB) at most 1600 px, plus a 400 px q75 thumbnail.
    pub async fn process_question(
        &self,
        bytes: Vec<u8>,
    ) -> Result<ProcessedQuestionImage, ImageProcessError> {
        self.run(bytes, |img| question_image(&img)).await
    }

    /// A diagram the AI wrote as SVG (S20, `docs/TRD.md` 6.16): rasterized
    /// by [`figure_raster::rasterize`], then stages 3–5 of the question
    /// pipeline. Same semaphore and time budget as an upload, so a diagram
    /// never runs beside another image job.
    pub async fn process_figure(
        &self,
        svg: String,
    ) -> Result<ProcessedQuestionImage, ImageProcessError> {
        self.run_blocking(move || question_image(&figure_raster::rasterize(&svg)?))
            .await
    }

    async fn run<T, F>(&self, bytes: Vec<u8>, work: F) -> Result<T, ImageProcessError>
    where
        T: Send + 'static,
        F: FnOnce(DynamicImage) -> Result<T, ImageProcessError> + Send + 'static,
    {
        if bytes.len() as u64 > self.max_bytes {
            return Err(ImageProcessError::TooLarge(self.max_bytes / 1_048_576));
        }
        self.run_blocking(move || {
            let img = decode(&bytes)?;
            drop(bytes);
            work(img)
        })
        .await
    }

    /// One job at a time on the blocking pool, within the time budget.
    async fn run_blocking<T, F>(&self, work: F) -> Result<T, ImageProcessError>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, ImageProcessError> + Send + 'static,
    {
        let _permit = self
            .permits
            .acquire()
            .await
            .map_err(|_| ImageProcessError::Internal("semaphore closed".into()))?;
        let task = tokio::task::spawn_blocking(work);
        match tokio::time::timeout(self.timeout, task).await {
            Ok(Ok(result)) => result,
            Ok(Err(join)) => Err(ImageProcessError::Internal(join.to_string())),
            Err(_) => Err(ImageProcessError::Timeout),
        }
    }
}

/// Stages 3–5 for a question picture: `full` WebP lossy q80 (q70 when the
/// first pass is above 300 KB) at most 1600 px, plus the 400 px thumbnail.
fn question_image(img: &DynamicImage) -> Result<ProcessedQuestionImage, ImageProcessError> {
    let full = downscale(img, QUESTION_FULL_MAX_PX)?;
    let mut full_webp = encode_webp_lossy(&full, 80.0)?;
    if full_webp.len() > QUESTION_FULL_TARGET_BYTES {
        full_webp = encode_webp_lossy(&full, 70.0)?;
    }
    let thumb_webp = encode_webp_lossy(&downscale(&full, QUESTION_THUMB_MAX_PX)?, 75.0)?;
    Ok(ProcessedQuestionImage {
        sha256: sha256_hex(&full_webp),
        width: full.width(),
        height: full.height(),
        full_webp,
        thumb_webp,
    })
}

/// Validates magic bytes and pixel count, decodes, applies EXIF orientation,
/// and drops every other piece of metadata by re-creating the pixel buffer.
fn decode(bytes: &[u8]) -> Result<DynamicImage, ImageProcessError> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ImageProcessError::Decode)?;
    match reader.format() {
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP) => {}
        _ => return Err(ImageProcessError::UnsupportedFormat),
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| ImageProcessError::Decode)?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(ImageProcessError::TooManyPixels);
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| ImageProcessError::Decode)?;
    img.apply_orientation(orientation);
    // RGBA8 everywhere: keeps PNG alpha, simplifies resizing and encoding.
    Ok(DynamicImage::ImageRgba8(img.into_rgba8()))
}

/// Shrinks so the longest side is at most `max_px`; never enlarges.
fn downscale(img: &DynamicImage, max_px: u32) -> Result<DynamicImage, ImageProcessError> {
    let (w, h) = (img.width(), img.height());
    let longest = w.max(h);
    if longest <= max_px {
        return Ok(img.clone());
    }
    let scale = f64::from(max_px) / f64::from(longest);
    let dw = ((f64::from(w) * scale).round() as u32).max(1);
    let dh = ((f64::from(h) * scale).round() as u32).max(1);
    let mut dst = DynamicImage::new(dw, dh, img.color());
    let mut resizer = Resizer::new();
    resizer
        .resize(
            img,
            &mut dst,
            &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3)),
        )
        .map_err(|e| ImageProcessError::Internal(e.to_string()))?;
    Ok(dst)
}

fn encode_webp_lossless(img: &DynamicImage) -> Result<Vec<u8>, ImageProcessError> {
    let rgba = img.to_rgba8();
    let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
    Ok(encoder.encode_lossless().to_vec())
}

fn encode_webp_lossy(img: &DynamicImage, quality: f32) -> Result<Vec<u8>, ImageProcessError> {
    let rgba = img.to_rgba8();
    let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
    Ok(encoder.encode(quality).to_vec())
}

fn encode_png(img: &DynamicImage) -> Result<Vec<u8>, ImageProcessError> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| ImageProcessError::Internal(e.to_string()))?;
    Ok(out.into_inner())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let img = ImageBuffer::from_fn(w, h, |x, y| {
            Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
        });
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[tokio::test]
    async fn logo_is_downscaled_to_512_with_favicons() {
        let processor = ImageProcessor::new(2_097_152);
        let out = processor.process_logo(png_bytes(1024, 768)).await.unwrap();
        let logo = image::load_from_memory(&out.logo_webp).unwrap();
        assert_eq!((logo.width(), logo.height()), (512, 384));
        let fav = image::load_from_memory(&out.favicon_32_png).unwrap();
        assert_eq!(fav.width(), 32);
        let fav = image::load_from_memory(&out.favicon_192_png).unwrap();
        assert_eq!(fav.width(), 192);
        assert_eq!(out.sha256.len(), 64);
    }

    #[tokio::test]
    async fn small_images_are_not_enlarged() {
        let processor = ImageProcessor::new(2_097_152);
        let out = processor
            .process_login_background(png_bytes(300, 200))
            .await
            .unwrap();
        let bg = image::load_from_memory(&out.webp).unwrap();
        assert_eq!((bg.width(), bg.height()), (300, 200));
    }

    /// Photo-like JPEG (gradients + film grain): a 2 MB input must land under
    /// 300 KB (`full`) and 40 KB (`thumb`).
    fn photo_jpeg_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut noise = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed & 0x3f) as u8
        };
        let img = ImageBuffer::from_fn(w, h, |x, y| {
            let r = ((x * 255) / w) as u8;
            let g = ((y * 255) / h) as u8;
            let b = (((x + y) * 255) / (w + h)) as u8;
            Rgba([
                r.saturating_add(noise()),
                g.saturating_add(noise()),
                b.saturating_add(noise()),
                255,
            ])
        });
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut out, ImageFormat::Jpeg)
            .unwrap();
        out.into_inner()
    }

    #[tokio::test]
    async fn question_image_gets_full_1600_and_thumb_400() {
        let processor = ImageProcessor::new(2_097_152);
        let out = processor
            .process_question(png_bytes(2400, 1350))
            .await
            .unwrap();
        let full = image::load_from_memory(&out.full_webp).unwrap();
        assert_eq!((full.width(), full.height()), (1600, 900));
        assert_eq!((out.width, out.height), (1600, 900));
        let thumb = image::load_from_memory(&out.thumb_webp).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (400, 225));
        assert_eq!(out.sha256.len(), 64);

        let small = processor
            .process_question(png_bytes(300, 200))
            .await
            .unwrap();
        assert_eq!((small.width, small.height), (300, 200), "tidak dibesarkan");
    }

    #[tokio::test]
    async fn two_megabyte_photo_compresses_below_targets() {
        let jpeg = photo_jpeg_bytes(2400, 1800);
        assert!(
            (1_500_000..=2_097_152).contains(&jpeg.len()),
            "fixture harus ~2 MB, dapat {}",
            jpeg.len()
        );
        let processor = ImageProcessor::new(2_097_152);
        let out = processor.process_question(jpeg).await.unwrap();
        assert!(
            out.full_webp.len() <= QUESTION_FULL_TARGET_BYTES,
            "full {} B",
            out.full_webp.len()
        );
        assert!(
            out.thumb_webp.len() <= 40 * 1024,
            "thumb {} B",
            out.thumb_webp.len()
        );
    }

    #[tokio::test]
    async fn rejects_non_image_and_oversized_input() {
        let processor = ImageProcessor::new(100);
        assert!(matches!(
            processor.process_logo(vec![0; 101]).await.unwrap_err(),
            ImageProcessError::TooLarge(_)
        ));
        let processor = ImageProcessor::new(2_097_152);
        assert!(matches!(
            processor
                .process_logo(b"<svg xmlns='x'></svg>".to_vec())
                .await
                .unwrap_err(),
            ImageProcessError::UnsupportedFormat
        ));
    }
}
