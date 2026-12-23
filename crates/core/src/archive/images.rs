//! The images in an archived transcript, as lossy WebP.
//!
//! They are base64 in the middle of a line of JSON, already compressed, so
//! zstd leaves them as they are and they end up a third of the archive. The
//! owner chose to give up some of their quality for that; everything around
//! them is still kept to the byte, and [`same`] is what says so.
//!
//! WebP because Claude's API reads it, so a restored subagent can go on.

use crate::util::{b64_decode, b64_encode};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Cursor, Read};
use std::ops::Range;

/// Text in a screenshot is still easy to read at this, at about a tenth of the
/// PNG's size.
const QUALITY: f32 = 80.0;

/// The largest picture decoded, so what one costs in memory is bounded: 200 MB
/// at four bytes a pixel. A larger one stays as it is.
const MAX_PIXELS: u64 = 50_000_000;

/// How deep in a line's JSON an image is looked for. Claude Code's are at
/// most six down.
const MAX_DEPTH: usize = 16;

/// Where in a line one image says what it is, and where its base64 is.
struct Image {
    kind: Range<usize>,
    data: Range<usize>,
}

/// Every image in one line of a transcript, in order.
///
/// Claude Code writes one twice, for the model and for itself:
/// `{"type":"base64","media_type":"image/png","data":"…"}` and
/// `{"base64":"…","type":"image/png"}`.
fn images(line: &str) -> Vec<Image> {
    fn walk(line: &str, value: &str, depth: usize, found: &mut Vec<Image>) {
        if depth == MAX_DEPTH || !value.contains("\"image/") {
            return;
        }
        if value.starts_with('[') {
            for item in serde_json::from_str::<Vec<&RawValue>>(value).unwrap_or_default() {
                walk(line, item.get(), depth + 1, found);
            }
        }
        if !value.starts_with('{') {
            return;
        }
        let object: BTreeMap<String, &RawValue> = serde_json::from_str(value).unwrap_or_default();
        let field = |name| object.get(name).map(|v| v.get());
        let (kind, data) = match field("type") {
            Some("\"base64\"") => (field("media_type"), field("data")),
            kind => (kind, field("base64")),
        };
        if let (Some(kind), Some(data)) = (kind, data)
            && kind.starts_with("\"image/")
            && data.starts_with('"')
        {
            // Both are slices of `line`. Without their quotes.
            let range = |s: &str| {
                let start = s.as_ptr().addr() - line.as_ptr().addr();
                start + 1..start + s.len() - 1
            };
            found.push(Image {
                kind: range(kind),
                data: range(data),
            });
            return;
        }
        for item in object.values() {
            walk(line, item.get(), depth + 1, found);
        }
    }
    let mut found = Vec::new();
    walk(line, line.trim(), 0, &mut found);
    found.sort_by_key(|image| image.data.start);
    found
}

/// `line` with the kind and base64 of each of its `images` replaced by the
/// pair in `with`, where there is one.
fn replaced(line: &str, images: &[Image], with: &[Option<(&str, &str)>]) -> String {
    let mut edits: Vec<(&Range<usize>, &str)> = images
        .iter()
        .zip(with)
        .filter_map(|(image, new)| new.map(|(kind, data)| (image, kind, data)))
        .flat_map(|(image, kind, data)| [(&image.kind, kind), (&image.data, data)])
        .collect();
    edits.sort_by_key(|(range, _)| range.start);
    let (mut out, mut at) = (String::new(), 0);
    for (range, new) in edits {
        out.push_str(&line[at..range.start]);
        out.push_str(new);
        at = range.end;
    }
    out + &line[at..]
}

/// `line` with its PNGs and JPEGs as WebP and how many there were, or `None`
/// if none got smaller for it.
pub fn converted(line: &[u8]) -> Option<(String, usize)> {
    let line = std::str::from_utf8(line).ok()?;
    let images = images(line);
    let smaller: Vec<Option<String>> = images
        .iter()
        .map(|image| {
            let data = &line[image.data.clone()];
            let new = b64_encode(&webp(&b64_decode(data)?)?);
            (new.len() < data.len()).then_some(new)
        })
        .collect();
    let with: Vec<_> = smaller
        .iter()
        .map(|new| Some(("image/webp", new.as_deref()?)))
        .collect();
    let n = with.iter().flatten().count();
    (n > 0).then(|| (replaced(line, &images, &with), n))
}

/// A picture as lossy WebP. `None` for one that cannot be decoded, and for
/// those that would lose more than some sharpness: an animation, and one that
/// needs the rotation or the colour profile this would leave out.
fn webp(bytes: &[u8]) -> Option<Vec<u8>> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let animated = bytes.windows(4).any(|chunk| chunk == b"acTL");
    match reader.format()? {
        ImageFormat::Png if !animated => {}
        ImageFormat::Jpeg => {}
        _ => return None,
    }
    let mut decoder = reader.into_decoder().ok()?;
    let upright = decoder.orientation().ok()? == Orientation::NoTransforms;
    if !upright || decoder.icc_profile().ok()?.is_some() {
        return None;
    }
    let picture = decoded(decoder)?;
    let (w, h) = (picture.width() as i32, picture.height() as i32);
    let mut out = std::ptr::null_mut();
    let alpha = picture.color().has_alpha();
    let pixels = match alpha {
        true => picture.into_rgba8().into_raw(),
        false => picture.into_rgb8().into_raw(),
    };
    // SAFETY: `pixels` is `h` rows of `w` pixels of three or four bytes, which
    // is what each function is told. `out` is read only for the length the
    // encoder returned, which is zero when it failed, and is freed once.
    unsafe {
        let len = match alpha {
            true => libwebp_sys::WebPEncodeRGBA(pixels.as_ptr(), w, h, w * 4, QUALITY, &mut out),
            false => libwebp_sys::WebPEncodeRGB(pixels.as_ptr(), w, h, w * 3, QUALITY, &mut out),
        };
        if out.is_null() {
            return None;
        }
        let encoded = std::slice::from_raw_parts(out, len).to_vec();
        libwebp_sys::WebPFree(out.cast());
        (len > 0).then_some(encoded)
    }
}

fn decoded(decoder: impl ImageDecoder) -> Option<DynamicImage> {
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    DynamicImage::from_decoder(decoder).ok()
}

/// The size of the picture in some base64, all of it having been decoded.
fn dimensions(base64: &str, format: Option<ImageFormat>) -> Option<(u32, u32)> {
    let bytes = b64_decode(base64)?;
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if format.is_some_and(|wanted| reader.format() != Some(wanted)) {
        return None;
    }
    let picture = decoded(reader.into_decoder().ok()?)?;
    Some((picture.width(), picture.height()))
}

/// Whether `archived` is what `plain` holds: the same bytes, except that an
/// image may be a whole WebP of the same size in the archive. With `grown`,
/// `plain` may go on after it, as an append-only file does.
///
/// It finds the images for itself in both, rather than being told where they
/// were put, so a mistake in putting them there is seen here.
pub fn same(archived: impl Read, plain: impl Read, grown: bool) -> io::Result<bool> {
    let (mut archived, mut plain) = (BufReader::new(archived), BufReader::new(plain));
    let (mut a, mut p) = (Vec::new(), Vec::new());
    loop {
        a.clear();
        p.clear();
        archived.read_until(b'\n', &mut a)?;
        plain.read_until(b'\n', &mut p)?;
        if a == p {
            match a.is_empty() {
                true => return Ok(true),
                false => continue,
            }
        }
        // The archive's end, which may be in the middle of a line.
        if grown && !a.ends_with(b"\n") && p.starts_with(&a) {
            return Ok(true);
        }
        if !same_line(&a, &p) {
            return Ok(false);
        }
    }
}

fn same_line(archived: &[u8], plain: &[u8]) -> bool {
    let (Ok(a), Ok(p)) = (std::str::from_utf8(archived), std::str::from_utf8(plain)) else {
        return false;
    };
    let (in_a, in_p) = (images(a), images(p));
    let with: Vec<_> = in_a
        .iter()
        .map(|image| Some((&a[image.kind.clone()], &a[image.data.clone()])))
        .collect();
    in_a.len() == in_p.len()
        && replaced(p, &in_p, &with) == a
        && in_a.iter().zip(&in_p).all(|(ia, ip)| {
            let (new, old) = (&a[ia.data.clone()], &p[ip.data.clone()]);
            if new == old {
                return a[ia.kind.clone()] == p[ip.kind.clone()];
            }
            let size = dimensions(new, Some(ImageFormat::WebP));
            a[ia.kind.clone()] == *"image/webp" && size.is_some() && size == dimensions(old, None)
        })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A picture with something in it, as a file of `format`.
    pub fn picture(format: ImageFormat) -> Vec<u8> {
        let picture = image::RgbImage::from_fn(96, 64, |x, y| {
            image::Rgb([(x * 2) as u8, (y * 3) as u8, ((x * 7) ^ (y * 5)) as u8])
        });
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, format).expect("an image");
        out.into_inner()
    }

    /// The two shapes Claude Code writes, around text that looks like them.
    pub fn line(picture: &[u8], kind: &str) -> String {
        let data = b64_encode(picture);
        let quoted = serde_json::to_string(&format!(
            r#"{{"type":"base64","media_type":"{kind}","data":"{data}"}}"#
        ))
        .expect("json");
        format!(
            r#"{{"uuid" : "u\u00e9/\/","message":{{"content":[{{"tool_use_id":"t","content":[{{"type":"image","source":{{"data":"{data}","type":"base64","media_type":"{kind}"}}}},{{"type":"text","text":{quoted}}}]}}]}},"toolUseResult":{{"type":"image","file":{{"base64":"{data}","type":"{kind}","originalSize":12}}}},"n":1.50}}"#
        ) + "\n"
    }

    #[test]
    fn only_the_images_of_a_line_change() {
        for (format, kind) in [
            (ImageFormat::Png, "image/png"),
            (ImageFormat::Jpeg, "image/jpeg"),
        ] {
            let old = line(&picture(format), kind);
            let (new, n) = converted(old.as_bytes()).expect("smaller");
            assert_eq!(n, 2);
            assert!(new.len() < old.len());
            // The copy inside a string is text, and stays.
            assert_eq!(new.matches(&b64_encode(&picture(format))).count(), 1);
            assert!(new.starts_with(r#"{"uuid" : "u\u00e9/\/","message""#));
            assert!(new.ends_with("\"originalSize\":12}},\"n\":1.50}\n"));
            assert!(same(new.as_bytes(), old.as_bytes(), false).unwrap());
            assert!(!same(old.as_bytes(), new.as_bytes(), false).unwrap());
            // Already done, so nothing is lost a second time.
            assert!(converted(new.as_bytes()).is_none());

            // And what it shows is still that picture.
            let at = &images(&new)[0].data;
            let after = image::load_from_memory(&b64_decode(&new[at.clone()]).unwrap()).unwrap();
            let before = image::load_from_memory(&picture(format)).unwrap();
            let (a, b) = (after.into_rgb8(), before.into_rgb8());
            assert_eq!(a.dimensions(), b.dimensions());
            let off: u64 = a
                .iter()
                .zip(b.iter())
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum();
            assert!(off / (a.len() as u64) < 20, "{}", off / (a.len() as u64));
        }
    }

    #[test]
    fn any_other_difference_is_one() {
        let old = line(&picture(ImageFormat::Png), "image/png");
        let new = converted(old.as_bytes()).unwrap().0;
        let differs = |new: &str| !same(new.as_bytes(), old.as_bytes(), false).unwrap();
        assert!(!differs(&new));
        for (from, to) in [
            ("1.50", "1.5"),
            ("\\u00e9", "é"),
            ("\"uuid\" :", "\"uuid\":"),
            ("image/webp", "image/png"),
            ("\"originalSize\":12", "\"originalSize\":13"),
            ("\n", ""),
        ] {
            assert!(new.contains(from), "{from}");
            assert!(differs(&new.replacen(from, to, 1)), "{from}");
        }
        // A picture that is cut short, or is not this one's size.
        let at = images(&new)[0].data.clone();
        let whole = b64_decode(&new[at.clone()]).unwrap();
        let small = image::RgbImage::new(8, 8);
        let mut other = Cursor::new(Vec::new());
        small.write_to(&mut other, ImageFormat::WebP).unwrap();
        for bad in [&whole[..whole.len() / 2], other.get_ref()] {
            let mut line = new.clone();
            line.replace_range(at.clone(), &b64_encode(bad));
            assert!(differs(&line));
        }
        // One more line on either side, and a line cut short.
        let two = format!("{new}{{}}\n");
        assert!(differs(&two));
        assert!(!same(new.as_bytes(), two.as_bytes(), false).unwrap());
        assert!(same(new.as_bytes(), two.as_bytes(), true).unwrap());
        assert!(same(&b"{\"a\":"[..], &b"{\"a\":1}\n"[..], true).unwrap());
        assert!(!same(&b"{\"a\":2"[..], &b"{\"a\":1}\n"[..], true).unwrap());
    }

    #[test]
    fn what_would_not_do_as_webp_is_left_exactly_as_it_is() {
        let png = picture(ImageFormat::Png);
        assert!(webp(&png).is_some());
        assert!(webp(&png[..png.len() / 2]).is_none(), "cut short");
        assert!(webp(&picture(ImageFormat::Gif)).is_none(), "maybe animated");
        assert!(webp(b"not an image").is_none());
        let mut animated = png.clone();
        animated.extend(b"acTL");
        assert!(webp(&animated).is_none());

        // An EXIF block saying the camera was held sideways.
        let jpeg = picture(ImageFormat::Jpeg);
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let turned = [&jpeg[..2], exif, &jpeg[2..]].concat();
        assert!(webp(&jpeg).is_some() && webp(&turned).is_none());

        // Black and white dots, which a PNG is good at and a WebP is not.
        let mut dots = Cursor::new(Vec::new());
        image::GrayImage::from_fn(96, 64, |x, y| {
            image::Luma([255 * (((x * x + 7 * y * y + x * y) / 5) % 2) as u8])
        })
        .write_to(&mut dots, ImageFormat::Png)
        .unwrap();
        let dots = dots.into_inner();
        assert!(webp(&dots).unwrap().len() > dots.len());
        assert!(converted(line(&dots, "image/png").as_bytes()).is_none());
    }
}
