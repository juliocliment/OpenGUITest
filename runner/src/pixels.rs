//! Pictures in the other formats that TestComplete reads and writes: BMP, JPEG, TIFF, GIF and ICO. Windows does it. Those of PNG are in `screen.rs`.

use crate::screen::Picture;
use std::path::Path;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapPixelFormat, BitmapPropertySet, BitmapTransform, BitmapTypedValue, ColorManagementMode, ExifOrientationMode};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::HSTRING;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format {
    Png,
    /// Its quality, from 1 to 100, and whether it goes without colours.
    Jpeg(i64, bool),
    /// The bits of each pixel. 0 is as they are.
    Bmp(i64),
    Tiff,
    Gif,
    Ico,
}

/// That of a file, by its ending.
pub fn of_file(file: &Path) -> Option<Format> {
    Some(match file.extension()?.to_string_lossy().to_lowercase().as_str() {
        "png" => Format::Png,
        "jpg" | "jpeg" | "jpe" | "jfif" => Format::Jpeg(100, false),
        "bmp" | "dib" => Format::Bmp(0),
        "tif" | "tiff" => Format::Tiff,
        "gif" => Format::Gif,
        "ico" => Format::Ico,
        _ => return None,
    })
}

pub fn encoded(p: &Picture, format: Format) -> Result<Vec<u8>, String> {
    let nothing = || "the picture has nothing in it".to_string();
    if p.width == 0 || p.height == 0 {
        return Err(nothing());
    }
    match format {
        Format::Png => p.png().ok_or_else(nothing),
        Format::Bmp(depth) => bmp(p, depth),
        Format::Ico => {
            if p.width > 256 || p.height > 256 {
                return Err(format!("an icon measures 256×256 at most, and the picture {}×{}", p.width, p.height));
            }
            // A BMP of 32 bits without its first 14 bytes, twice as high because its mask goes after it, here without anything transparent.
            let mut data = bmp(p, 32)?.split_off(14);
            data[8..12].copy_from_slice(&(p.height as i32 * 2).to_le_bytes());
            data[40..].iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
            data.resize(data.len() + p.width.div_ceil(32) * 4 * p.height, 0);
            let mut out = vec![0, 0, 1, 0, 1, 0, p.width as u8, p.height as u8, 0, 0, 1, 0, 32, 0];
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(22u32.to_le_bytes());
            out.extend(data);
            Ok(out)
        }
        Format::Jpeg(..) | Format::Tiff | Format::Gif => {
            let gray = matches!(format, Format::Jpeg(_, true));
            let data: Vec<u8> = p.rgb.chunks_exact(3).flat_map(|c| {
                let [r, g, b] = if gray { [((u32::from(c[0]) * 299 + u32::from(c[1]) * 587 + u32::from(c[2]) * 114) / 1000) as u8; 3] } else { [c[0], c[1], c[2]] };
                [b, g, r, 255]
            }).collect();
            let (width, height) = (p.width as u32, p.height as u32);
            apart(move || {
                let stream = InMemoryRandomAccessStream::new()?;
                let encoder = match format {
                    Format::Jpeg(quality, _) => {
                        let options = BitmapPropertySet::new()?;
                        let quality = windows::Foundation::PropertyValue::CreateSingle(quality.clamp(1, 100) as f32 / 100.0)?;
                        options.Insert(&HSTRING::from("ImageQuality"), &BitmapTypedValue::Create(&quality, windows::Foundation::PropertyType::Single)?)?;
                        BitmapEncoder::CreateWithEncodingOptionsAsync(BitmapEncoder::JpegEncoderId()?, &stream, &options)?.join()?
                    }
                    Format::Gif => BitmapEncoder::CreateAsync(BitmapEncoder::GifEncoderId()?, &stream)?.join()?,
                    _ => BitmapEncoder::CreateAsync(BitmapEncoder::TiffEncoderId()?, &stream)?.join()?,
                };
                encoder.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, width, height, 96.0, 96.0, &data)?;
                encoder.FlushAsync()?.join()?;
                let size = stream.Size()? as u32;
                let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
                reader.LoadAsync(size)?.join()?;
                let mut out = vec![0; size as usize];
                reader.ReadBytes(&mut out)?;
                Ok(out)
            })
        }
    }
}

/// Without compression, from the last line to the first one.
fn bmp(p: &Picture, depth: i64) -> Result<Vec<u8>, String> {
    let bits: u16 = match depth {
        0 | 24 => 24,
        15 | 16 => 16,
        32 => 32,
        n => return Err(format!("a BMP of {n} bits is not implemented: it is 15, 16, 24 or 32")),
    };
    // Those of 16 bits, with their three masks: 6 for the green one, that 15 does not have.
    let masks: &[u32] = if depth == 16 { &[0xf800, 0x7e0, 0x1f] } else { &[] };
    let line = (p.width * usize::from(bits) / 8).next_multiple_of(4);
    let start = 54 + masks.len() * 4;
    let size = line * p.height;
    let mut out = b"BM".to_vec();
    out.extend(((start + size) as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend((start as u32).to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((p.width as i32).to_le_bytes());
    out.extend((p.height as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(bits.to_le_bytes());
    out.extend((if masks.is_empty() { 0u32 } else { 3 }).to_le_bytes());
    out.extend((size as u32).to_le_bytes());
    // 96 points by inch.
    out.extend(3780u32.to_le_bytes());
    out.extend(3780u32.to_le_bytes());
    out.extend([0; 8]);
    out.extend(masks.iter().flat_map(|m| m.to_le_bytes()));
    for row in p.rgb.chunks_exact(p.width * 3).rev() {
        let from = out.len();
        for c in row.chunks_exact(3) {
            let [r, g, b] = [c[0], c[1], c[2]].map(u16::from);
            match depth {
                15 => out.extend((r >> 3 << 10 | g >> 3 << 5 | b >> 3).to_le_bytes()),
                16 => out.extend((r >> 3 << 11 | g >> 2 << 5 | b >> 3).to_le_bytes()),
                32 => out.extend([c[2], c[1], c[0], 0]),
                _ => out.extend([c[2], c[1], c[0]]),
            }
        }
        out.resize(from + line, 0);
    }
    Ok(out)
}

/// A picture of any of them, without its transparency.
pub fn decoded(data: Vec<u8>) -> Result<Picture, String> {
    apart(move || {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
        writer.WriteBytes(&data)?;
        writer.StoreAsync()?.join()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let (width, height) = (decoder.PixelWidth()? as usize, decoder.PixelHeight()? as usize);
        let pixels = decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, &BitmapTransform::new()?, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?.join()?;
        let rgb = pixels.DetachPixelData()?.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        Ok(Picture { left: 0, top: 0, width, height, rgb })
    })
}

/// Windows answers later, and the thread of the tests is the one that attends to the scripts.
fn apart<T: Send + 'static>(what: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Result<T, String> {
    std::thread::spawn(what).join().map_err(|_| "Windows could not do it".to_string())?.map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Picture {
        let rgb = (0..12 * 8).flat_map(|i| if i % 12 < 6 { [255, 0, 0] } else { [0, 0, 255] }).collect();
        Picture { left: 0, top: 0, width: 12, height: 8, rgb }
    }

    #[test]
    fn each_format_is_written_and_read() {
        let p = picture();
        for (name, begins) in [("a.PNG", &b"\x89PNG"[..]), ("a.bmp", b"BM"), ("a.dib", b"BM"), ("a.tif", b"II"), ("a.gif", b"GIF"), ("a.ico", &[0, 0, 1, 0]), ("a.jfif", &[0xff, 0xd8])] {
            let data = encoded(&p, of_file(Path::new(name)).unwrap()).unwrap();
            assert!(data.starts_with(begins), "{name}");
            let back = decoded(data).unwrap();
            assert_eq!((back.width, back.height), (12, 8), "{name}");
            // That of JPEG is only alike, more so where two colours meet.
            let same = |x: usize| back.rgb[x * 3..][..3].iter().zip(&p.rgb[x * 3..][..3]).all(|(a, b)| a.abs_diff(*b) < 20);
            assert!(if name.ends_with("jfif") { same(0) && same(11) } else { back.different(&p, 0) == Some(0) }, "{name}");
        }
        assert_eq!(of_file(Path::new("a.txt")), None);
        for (depth, near) in [(15, 7), (16, 7), (24, 0), (32, 0)] {
            assert_eq!(decoded(encoded(&p, Format::Bmp(depth)).unwrap()).unwrap().different(&p, near), Some(0), "{depth}");
        }
        assert!(encoded(&p, Format::Bmp(8)).unwrap_err().contains("not implemented") && decoded(b"nothing".to_vec()).is_err());
        let (good, bad, gray) = (encoded(&p, Format::Jpeg(100, false)).unwrap(), encoded(&p, Format::Jpeg(1, false)).unwrap(), decoded(encoded(&p, Format::Jpeg(100, true)).unwrap()).unwrap());
        assert!(bad.len() < good.len() && gray.rgb.chunks_exact(3).all(|c| c[0].abs_diff(c[2]) < 3));
    }
}
