//! Lettura dei metadati EXIF/XMP (inclusi i campi DJI `drone-dji`) e classificazione dei file.
use crate::gpano::{crop_from_gpano, parse_ns};
use crate::imageio::{read_size, sniff, Format};
use crate::jpegmeta;
use crate::types::*;
use anyhow::Result;
use std::io::Read;
use std::path::Path;

pub const SUPPORTED_EXT: &[&str] = &["jpg", "jpeg", "tif", "tiff", "png"];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| SUPPORTED_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Pacchetto XMP del file (JPEG APP1, PNG iTXt, TIFF tag 700).
pub fn read_xmp(path: &Path, head: &[u8], fmt: Format) -> Option<String> {
    match fmt {
        Format::Jpeg => jpegmeta::get_xmp(head),
        Format::Png => {
            let f = std::fs::File::open(path).ok()?;
            let dec = png::Decoder::new(std::io::BufReader::new(f));
            let r = dec.read_info().ok()?;
            let info = r.info();
            for c in &info.utf8_text {
                if c.keyword == "XML:com.adobe.xmp" {
                    return c.get_text().ok();
                }
            }
            None
        }
        Format::Tiff => {
            let f = std::fs::File::open(path).ok()?;
            let mut d = tiff::decoder::Decoder::new(std::io::BufReader::new(f)).ok()?;
            // il tag XMP (700) è di tipo BYTE: il decoder lo restituisce come lista di interi
            let v = d.find_tag(tiff::tags::Tag::Unknown(700)).ok()??.into_u64_vec().ok()?;
            let bytes: Vec<u8> = v.into_iter().map(|b| b as u8).collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        Format::Unknown => None,
    }
}

fn exif_f64(e: &exif::Exif, tag: exif::Tag) -> Option<f64> {
    let f = e.get_field(tag, exif::In::PRIMARY)?;
    match &f.value {
        exif::Value::Rational(v) if !v.is_empty() => Some(v[0].to_f64()),
        exif::Value::SRational(v) if !v.is_empty() => Some(v[0].to_f64()),
        exif::Value::Short(v) if !v.is_empty() => Some(v[0] as f64),
        exif::Value::Long(v) if !v.is_empty() => Some(v[0] as f64),
        _ => None,
    }
}

fn exif_str(e: &exif::Exif, tag: exif::Tag) -> Option<String> {
    let f = e.get_field(tag, exif::In::PRIMARY)?;
    if let exif::Value::Ascii(v) = &f.value {
        let s = v.first().map(|b| String::from_utf8_lossy(b).trim().trim_end_matches('\0').to_string())?;
        if s.is_empty() { None } else { Some(s) }
    } else {
        None
    }
}

fn exif_dms(e: &exif::Exif, tag: exif::Tag, reftag: exif::Tag) -> Option<f64> {
    let f = e.get_field(tag, exif::In::PRIMARY)?;
    let exif::Value::Rational(v) = &f.value else { return None };
    if v.len() < 3 {
        return None;
    }
    let mut d = v[0].to_f64() + v[1].to_f64() / 60.0 + v[2].to_f64() / 3600.0;
    if let Some(r) = exif_str(e, reftag) {
        if r.starts_with('S') || r.starts_with('W') {
            d = -d;
        }
    }
    if d.is_finite() { Some(d) } else { None }
}

fn parse_exif_date(s: &str) -> Option<String> {
    chrono::NaiveDateTime::parse_from_str(s.trim(), "%Y:%m:%d %H:%M:%S")
        .ok()
        .map(|d| d.format("%Y-%m-%dT%H:%M:%S").to_string())
}

pub fn read_meta(path: &Path) -> Result<ImageMeta> {
    let md = std::fs::metadata(path)?;
    let mut head = vec![0u8; (md.len() as usize).min(1024 * 1024)];
    {
        let mut f = std::fs::File::open(path)?;
        f.read_exact(&mut head)?;
    }
    let fmt = sniff(&head);
    let mut m = ImageMeta {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        size: md.len(),
        mtime_ms: md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0),
        format: fmt.as_str().into(),
        width: 0,
        height: 0,
        make: None,
        model: None,
        capture_date: None,
        focal_length: None,
        focal_length35: None,
        gps: None,
        gimbal: None,
        flight: None,
        gpano: None,
        kind: FileKind::Unsupported,
        kind_reason: String::new(),
    };
    if fmt == Format::Unknown {
        m.kind_reason = "formato non riconosciuto".into();
        return Ok(m);
    }
    let (w, h) = match read_size(path) {
        Ok(s) => s,
        Err(_) => {
            m.kind_reason = "dimensioni non leggibili (file danneggiato?)".into();
            return Ok(m);
        }
    };
    m.width = w;
    m.height = h;

    let ex = if fmt == Format::Jpeg {
        exif::Reader::new().read_from_container(&mut std::io::Cursor::new(&head)).ok()
    } else {
        std::fs::File::open(path)
            .ok()
            .and_then(|f| exif::Reader::new().read_from_container(&mut std::io::BufReader::new(f)).ok())
    };
    if let Some(e) = &ex {
        m.make = exif_str(e, exif::Tag::Make);
        m.model = exif_str(e, exif::Tag::Model);
        m.capture_date = exif_str(e, exif::Tag::DateTimeOriginal)
            .or_else(|| exif_str(e, exif::Tag::DateTime))
            .and_then(|s| parse_exif_date(&s));
        m.focal_length = exif_f64(e, exif::Tag::FocalLength);
        m.focal_length35 = exif_f64(e, exif::Tag::FocalLengthIn35mmFilm);
        if let (Some(lat), Some(lon)) = (
            exif_dms(e, exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef),
            exif_dms(e, exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef),
        ) {
            if !(lat == 0.0 && lon == 0.0) {
                m.gps = Some(Gps { lat, lon, alt: exif_f64(e, exif::Tag::GPSAltitude) });
            }
        }
    }
    let xmp = read_xmp(path, &head, fmt);
    if let Some(x) = &xmp {
        let dji = parse_ns(x, "drone-dji");
        let f = |k: &str| dji.get(k).and_then(|v| v.trim().trim_start_matches('+').parse::<f64>().ok());
        if let (Some(y), Some(p)) = (f("GimbalYawDegree"), f("GimbalPitchDegree")) {
            m.gimbal = Some(Ypr { yaw: y, pitch: p, roll: f("GimbalRollDegree").unwrap_or(0.0) });
        }
        if let Some(y) = f("FlightYawDegree") {
            m.flight = Some(Ypr { yaw: y, pitch: f("FlightPitchDegree").unwrap_or(0.0), roll: f("FlightRollDegree").unwrap_or(0.0) });
        }
        if m.gps.is_none() {
            if let (Some(lat), Some(lon)) = (f("GpsLatitude").or(f("GPSLatitude")), f("GpsLongitude").or(f("GPSLongitude"))) {
                if !(lat == 0.0 && lon == 0.0) {
                    m.gps = Some(Gps { lat, lon, alt: f("AbsoluteAltitude") });
                }
            }
        }
        let gp = parse_ns(x, "GPano");
        if !gp.is_empty() {
            m.gpano = Some(GPanoMeta {
                projection: gp.get("ProjectionType").cloned(),
                heading: gp.get("PoseHeadingDegrees").and_then(|v| v.parse().ok()),
                crop: crop_from_gpano(&gp, w, h),
            });
        }
    }
    classify(&mut m);
    Ok(m)
}

pub fn is_dji(make: Option<&str>, model: Option<&str>) -> bool {
    make.map(|s| s.to_ascii_lowercase().contains("dji")).unwrap_or(false)
        || model.map(|s| { let u = s.to_ascii_uppercase(); u.starts_with("FC") || u.starts_with("L1") || u.starts_with("L2") }).unwrap_or(false)
}

pub fn classify(m: &mut ImageMeta) {
    let ratio = m.width as f64 / m.height.max(1) as f64;
    if let Some(g) = &m.gpano {
        if g.projection.as_deref().map(|p| p.to_ascii_lowercase().contains("equirect")).unwrap_or(false) {
            m.kind = FileKind::Equirect;
            m.kind_reason = "metadati GPano equirettangolari".into();
            return;
        }
    }
    if (ratio - 2.0).abs() < 0.02 {
        m.kind = FileKind::Equirect;
        m.kind_reason = "proporzioni 2:1 (equirettangolare)".into();
        return;
    }
    if m.gimbal.is_some() {
        m.kind = FileKind::SphereSource;
        m.kind_reason = if is_dji(m.make.as_deref(), m.model.as_deref()) {
            "scatto DJI con orientamento del gimbal".into()
        } else {
            "scatto con orientamento del gimbal".into()
        };
        return;
    }
    m.kind = FileKind::Photo;
    m.kind_reason = if ratio > 2.05 {
        "panorama parziale senza metadati GPano".into()
    } else {
        "fotografia senza dati di orientamento del gimbal".into()
    };
}
