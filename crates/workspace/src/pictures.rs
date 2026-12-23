//! Pictures of a project: screenshots, scanned forms and photos of a whiteboard.

use std::{io::Cursor, path::Path};

use fuku_engine::Picture;
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader,
    codecs::jpeg::JpegEncoder, imageops::FilterType, metadata::Orientation,
};

const KINDS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];
/// Pixels on one side. AI services shrink larger pictures, and small letters get lost.
const LARGEST: u32 = 1568;
/// A screenshot of a long page is cut into parts of a readable size.
const MOST_PARTS: u32 = 6;
/// Services refuse pictures of more than 5 MB, and Base64 adds a third.
const HEAVIEST: usize = 3 * 1024 * 1024;
const QUALITY: u8 = 85;

pub fn is_picture(path: &str) -> bool {
    let end = Path::new(path).extension();
    end.is_some_and(|end| KINDS.contains(&&end.to_string_lossy().to_lowercase()[..]))
}

/// Width and height in pixels.
pub fn size(data: &[u8]) -> Option<(u32, u32)> {
    let reader = ImageReader::new(Cursor::new(data));
    reader.with_guessed_format().ok()?.into_dimensions().ok()
}

/// The picture as a person sees it, and whether that differs from what the file says. Phones store photos lying on
/// their side.
fn upright(data: &[u8]) -> Option<(DynamicImage, bool)> {
    let reader = ImageReader::new(Cursor::new(data));
    let mut decoder = reader.with_guessed_format().ok()?.into_decoder().ok()?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(turn);
    Some((picture, turn != Orientation::NoTransforms))
}

fn png(picture: &DynamicImage) -> Option<Picture> {
    let mut data = Vec::new();
    let written = picture.write_to(&mut Cursor::new(&mut data), ImageFormat::Png);
    written.ok()?;
    let kind = "image/png";
    Some(Picture { kind, data })
}

fn jpeg(picture: &DynamicImage) -> Option<Picture> {
    let mut data = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut data, QUALITY);
    picture.to_rgb8().write_with_encoder(encoder).ok()?;
    let kind = "image/jpeg";
    Some(Picture { kind, data })
}

/// What can be sent as it is.
fn known(data: &[u8]) -> Option<&'static str> {
    match image::guess_format(data).ok()? {
        ImageFormat::Png => Some("image/png"),
        ImageFormat::Jpeg => Some("image/jpeg"),
        _ => None,
    }
}

/// For the agent: small enough to be sent, and large enough to be read. Several parts from top to bottom when the
/// picture is long.
pub fn for_agent(data: &[u8]) -> Option<Vec<Picture>> {
    let (picture, turned) = upright(data)?;
    let (width, height) = picture.dimensions();
    if width.max(height) <= LARGEST
        && data.len() <= HEAVIEST
        && !turned
        && let Some(kind) = known(data)
    {
        let data = data.into();
        return Some(vec![Picture { kind, data }]);
    }
    let across = f64::from(LARGEST) / f64::from(width);
    let along = f64::from(LARGEST * MOST_PARTS) / f64::from(height);
    let scale = across.min(along).min(1.0);
    let smaller = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    let picture = if scale < 1.0 {
        picture.resize_exact(smaller(width), smaller(height), FilterType::CatmullRom)
    } else {
        picture
    };
    let (width, height) = picture.dimensions();
    let parts = height.div_ceil(LARGEST);
    let each = height.div_ceil(parts);
    let part = |number: u32| {
        let top = number * each;
        let part = picture.crop_imm(0, top, width, each.min(height - top));
        png(&part)
            .filter(|part| part.data.len() <= HEAVIEST)
            .or_else(|| jpeg(&part))
    };
    (0..parts).map(part).collect()
}

/// For a document: PNG or JPG in its own size, which Word, Excel and LaTeX all understand.
pub fn for_document(data: Vec<u8>) -> Option<(&'static str, Vec<u8>)> {
    let kind = known(&data);
    // Decoding takes a while and is only needed for photos and other formats.
    if kind == Some("image/png") {
        return Some(("png", data));
    }
    let (picture, turned) = upright(&data)?;
    match kind {
        Some(_) if !turned => Some(("jpg", data)),
        Some(_) => jpeg(&picture).map(|picture| ("jpg", picture.data)),
        None => png(&picture).map(|picture| ("png", picture.data)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let picture = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, 90])
        });
        let mut data = Vec::new();
        let written = picture.write_to(&mut Cursor::new(&mut data), format);
        written.unwrap();
        data
    }

    fn sizes(pictures: &[Picture]) -> Vec<(u32, u32)> {
        pictures
            .iter()
            .map(|picture| size(&picture.data).unwrap())
            .collect()
    }

    #[test]
    fn the_agent_gets_pictures_of_a_readable_size() {
        let small = sample(300, 200, ImageFormat::Png);
        let shown = for_agent(&small).unwrap();
        assert_eq!((shown[0].kind, &shown[0].data), ("image/png", &small));
        let wide = for_agent(&sample(3136, 1000, ImageFormat::Jpeg)).unwrap();
        assert_eq!(sizes(&wide), [(1568, 500)]);
        // A page that was scrolled for the screenshot.
        let long = for_agent(&sample(400, 4000, ImageFormat::Png)).unwrap();
        assert_eq!(sizes(&long), [(400, 1334), (400, 1334), (400, 1332)]);
        let endless = for_agent(&sample(100, 20_000, ImageFormat::Png)).unwrap();
        assert_eq!(endless.len(), 6);
        assert_eq!(for_agent(b"nothing"), None);
    }

    #[test]
    fn documents_get_formats_that_word_knows() {
        for (format, kind) in [
            (ImageFormat::Png, "png"),
            (ImageFormat::Jpeg, "jpg"),
            (ImageFormat::WebP, "png"),
            (ImageFormat::Bmp, "png"),
        ] {
            let (found, data) = for_document(sample(30, 20, format)).unwrap();
            assert_eq!((found, size(&data)), (kind, Some((30, 20))));
        }
        // A photo that says that it lies on its side.
        let mut photo = sample(30, 20, ImageFormat::Jpeg);
        let turned = b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        photo.splice(2..2, turned.iter().copied());
        assert_eq!(size(&for_document(photo).unwrap().1), Some((20, 30)));
    }

    #[test]
    fn pictures_are_known_by_their_names() {
        assert!(is_picture("a/Màn hình (3).PNG") && is_picture("b.jpeg"));
        assert!(!is_picture("png") && !is_picture("a.svg") && !is_picture("a.docx"));
    }
}
