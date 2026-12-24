//! Decodifica e codifica delle immagini (JPEG, PNG, TIFF) con metadati incorporati.
use anyhow::{anyhow, Context, Result};
use image::{ImageReader, RgbImage};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpeg,
    Png,
    Tiff,
    Unknown,
}

impl Format {
    pub fn as_str(&self) -> &'static str {
        match self {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
            Format::Tiff => "tiff",
            Format::Unknown => "unknown",
        }
    }
    pub fn ext(&self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Tiff => "tif",
            Format::Unknown => "bin",
        }
    }
}

pub fn sniff(buf: &[u8]) -> Format {
    if buf.len() < 8 {
        return Format::Unknown;
    }
    if buf[0] == 0xFF && buf[1] == 0xD8 {
        return Format::Jpeg;
    }
    if buf[..4] == [0x89, b'P', b'N', b'G'] {
        return Format::Png;
    }
    if buf[..4] == [b'I', b'I', 42, 0] || buf[..4] == [b'M', b'M', 0, 42] {
        return Format::Tiff;
    }
    Format::Unknown
}

pub fn sniff_file(path: &Path) -> Format {
    use std::io::Read;
    let mut b = [0u8; 8];
    match std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut b)) {
        Ok(_) => sniff(&b),
        Err(_) => Format::Unknown,
    }
}

/// Dimensioni senza decodificare i pixel.
pub fn read_size(path: &Path) -> Result<(u32, u32)> {
    let r = ImageReader::open(path)?.with_guessed_format()?;
    Ok(r.into_dimensions()?)
}

pub fn decode_file(path: &Path) -> Result<RgbImage> {
    let mut r = ImageReader::open(path)
        .with_context(|| format!("impossibile aprire {}", path.display()))?
        .with_guessed_format()?;
    r.no_limits();
    let img = r
        .decode()
        .map_err(|e| anyhow!("decodifica non riuscita per {}: {e}", path.display()))?;
    Ok(img.into_rgb8())
}

pub fn decode_bytes(buf: &[u8]) -> Result<RgbImage> {
    let mut r = ImageReader::new(Cursor::new(buf)).with_guessed_format()?;
    r.no_limits();
    Ok(r.decode()?.into_rgb8())
}

/// JPEG con segmenti APPn aggiuntivi (es. EXIF e XMP in APP1).
pub fn encode_jpeg(img: &RgbImage, quality: u8, app1_segments: &[Vec<u8>]) -> Result<Vec<u8>> {
    if img.width() > 65535 || img.height() > 65535 {
        return Err(anyhow!("JPEG limitato a 65535 pixel per lato"));
    }
    let mut out = Vec::with_capacity((img.width() * img.height()) as usize / 3);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
    for seg in app1_segments {
        enc.add_app_segment(1, seg).map_err(|e| anyhow!("segmento APP1: {e:?}"))?;
    }
    enc.encode(img.as_raw(), img.width() as u16, img.height() as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| anyhow!("codifica JPEG: {e:?}"))?;
    Ok(out)
}

pub fn encode_png(img: &RgbImage, xmp: Option<&str>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width(), img.height());
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        if let Some(x) = xmp {
            enc.add_itxt_chunk("XML:com.adobe.xmp".to_string(), x.to_string())?;
        }
        let mut w = enc.write_header()?;
        w.write_image_data(img.as_raw())?;
        w.finish()?;
    }
    Ok(out)
}

pub fn encode_tiff(img: &RgbImage, xmp: Option<&str>, deflate: bool) -> Result<Vec<u8>> {
    use tiff::encoder::{colortype, compression, TiffEncoder};
    use tiff::tags::Tag;
    let mut cur = Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut cur)?;
        let (w, h) = img.dimensions();
        macro_rules! write_img {
            ($c:expr) => {{
                let mut im = enc.new_image_with_compression::<colortype::RGB8, _>(w, h, $c)?;
                im.encoder().write_tag(Tag::Software, "DJI Sphere Studio")?;
                if let Some(x) = xmp {
                    im.encoder().write_tag(Tag::Unknown(700), x.as_bytes())?;
                }
                im.rows_per_strip(64.min(h))?;
                im.write_data(img.as_raw())?;
            }};
        }
        if deflate {
            write_img!(compression::Deflate::default());
        } else {
            write_img!(compression::Uncompressed);
        }
    }
    Ok(cur.into_inner())
}

/// Ridimensionamento di qualità (filtro triangolare con supporto scalato = media d'area in riduzione).
pub fn resize(img: &RgbImage, w: u32, h: u32) -> RgbImage {
    let (w, h) = (w.max(1), h.max(1));
    if img.dimensions() == (w, h) {
        return img.clone();
    }
    // riduzioni forti: prima un dimezzamento rapido a box, poi il filtro preciso
    let mut src = std::borrow::Cow::Borrowed(img);
    while src.width() / 2 >= w * 2 && src.height() / 2 >= h * 2 {
        src = std::borrow::Cow::Owned(half(&src));
    }
    image::imageops::resize(src.as_ref(), w, h, image::imageops::FilterType::Triangle)
}

/// Dimezzamento con media 2x2 (parallelo).
pub fn half(img: &RgbImage) -> RgbImage {
    use rayon::prelude::*;
    let (w, h) = (img.width() / 2, img.height() / 2);
    let sw = img.width() as usize;
    let src = img.as_raw();
    let mut out = vec![0u8; (w * h * 3) as usize];
    out.par_chunks_mut((w * 3) as usize).enumerate().for_each(|(y, row)| {
        let r0 = (2 * y) * sw * 3;
        let r1 = (2 * y + 1) * sw * 3;
        for x in 0..w as usize {
            for c in 0..3 {
                let a = src[r0 + 6 * x + c] as u32
                    + src[r0 + 6 * x + 3 + c] as u32
                    + src[r1 + 6 * x + c] as u32
                    + src[r1 + 6 * x + 3 + c] as u32;
                row[3 * x + c] = ((a + 2) / 4) as u8;
            }
        }
    });
    RgbImage::from_raw(w, h, out).unwrap()
}

/// Scrittura atomica (file temporaneo + rinomina): un errore non lascia file corrotti.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("part")
    ));
    std::fs::write(&tmp, data).with_context(|| format!("scrittura di {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("rinomina in {}", path.display()))?;
    Ok(())
}
