//! Smaller copies of uploaded images, made once at upload so a frontend can
//! serve a `srcset` without resizing anything on the fly.

use std::collections::BTreeMap;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use laravel::{storage, task};

use crate::models::MediaSize;

/// Each size's name and width. Sizes wider than the original are skipped.
const WIDTHS: &[(&str, u32)] = &[("small", 480), ("medium", 768), ("large", 1280), ("xlarge", 1920)];
const THUMBNAIL: u32 = 300;
const JPEG_QUALITY: u8 = 82;
/// Images with more pixels than this are stored but not resized.
const MAX_PIXELS: u64 = 60_000_000;

struct Copy {
    name: &'static str,
    bytes: Vec<u8>,
    width: u32,
    height: u32,
}

/// Whether sizes are generated for this type. Other formats keep only the original.
pub fn resizable(mime_type: &str) -> bool {
    matches!(mime_type, "image/jpeg" | "image/png")
}

/// Makes and stores every size of an image, beside the original at `path`.
pub async fn generate(
    disk: &str,
    path: &str,
    mime_type: &str,
    original: Vec<u8>,
) -> laravel::Result<BTreeMap<String, MediaSize>> {
    let mut sizes = BTreeMap::new();

    if !resizable(mime_type) {
        return Ok(sizes);
    }

    let format = if mime_type == "image/png" {
        ImageFormat::Png
    } else {
        ImageFormat::Jpeg
    };
    // A file that claims to be an image but cannot be decoded keeps only its original.
    let copies = task::spawn_blocking(move || copies(&original, format).unwrap_or_default()).await?;

    let (stem, extension) = path.rsplit_once('.').unwrap_or((path, "jpg"));
    let disk_handle = storage::disk(disk)?;

    for copy in copies {
        let copy_path = format!("{stem}-{}x{}.{extension}", copy.width, copy.height);

        disk_handle.put(&copy_path, copy.bytes).await?;
        sizes.insert(
            copy.name.to_owned(),
            MediaSize {
                path: copy_path,
                width: copy.width,
                height: copy.height,
            },
        );
    }

    Ok(sizes)
}

/// Removes the stored copies of an image.
pub async fn remove(disk: &str, sizes: &BTreeMap<String, MediaSize>) -> laravel::Result<()> {
    let disk = storage::disk(disk)?;

    for size in sizes.values() {
        disk.delete(&size.path).await?;
    }

    Ok(())
}

fn copies(original: &[u8], format: ImageFormat) -> image::ImageResult<Vec<Copy>> {
    let mut decoder = ImageReader::with_format(Cursor::new(original), format).into_decoder()?;
    let (width, height) = decoder.dimensions();

    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Ok(Vec::new());
    }

    // Phones store photos sideways and say so in EXIF, which resized copies would lose.
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);

    let mut copies = vec![encode(
        "thumbnail",
        &image.resize_to_fill(THUMBNAIL, THUMBNAIL, FilterType::CatmullRom),
        format,
    )?];

    for (name, width) in WIDTHS {
        if *width < image.width() {
            copies.push(encode(
                name,
                &image.resize(*width, u32::MAX, FilterType::CatmullRom),
                format,
            )?);
        }
    }

    Ok(copies)
}

fn encode(name: &'static str, image: &DynamicImage, format: ImageFormat) -> image::ImageResult<Copy> {
    let mut bytes = Vec::new();

    if format == ImageFormat::Jpeg {
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).encode_image(&image.to_rgb8())?;
    } else {
        image.write_to(&mut Cursor::new(&mut bytes), format)?;
    }

    Ok(Copy {
        name,
        bytes,
        width: image.width(),
        height: image.height(),
    })
}
