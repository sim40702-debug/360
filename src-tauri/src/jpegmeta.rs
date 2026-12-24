//! Segmenti JPEG: lettura di EXIF/XMP, adattamento EXIF per il panorama, costruzione EXIF minimale.

pub const XMP_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub const EXIF_HEADER: &[u8] = b"Exif\0\0";

pub struct Segment<'a> {
    pub marker: u8,
    pub payload: &'a [u8],
}

pub fn segments(buf: &[u8]) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    if buf.len() < 4 || buf[0] != 0xFF || buf[1] != 0xD8 {
        return out;
    }
    let mut i = 2usize;
    while i + 4 <= buf.len() {
        if buf[i] != 0xFF {
            break;
        }
        let m = buf[i + 1];
        if m == 0xDA || m == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([buf[i + 2], buf[i + 3]]) as usize;
        if len < 2 || i + 2 + len > buf.len() {
            break;
        }
        out.push(Segment { marker: m, payload: &buf[i + 4..i + 2 + len] });
        i += 2 + len;
    }
    out
}

pub fn get_xmp(buf: &[u8]) -> Option<String> {
    segments(buf)
        .into_iter()
        .find(|s| s.marker == 0xE1 && s.payload.starts_with(XMP_HEADER))
        .map(|s| String::from_utf8_lossy(&s.payload[XMP_HEADER.len()..]).into_owned())
}

/// Payload APP1 EXIF completo (inclusa l'intestazione "Exif\0\0").
pub fn get_exif(buf: &[u8]) -> Option<Vec<u8>> {
    segments(buf)
        .into_iter()
        .find(|s| s.marker == 0xE1 && s.payload.starts_with(EXIF_HEADER))
        .map(|s| s.payload.to_vec())
}

pub fn xmp_segment(xmp: &str) -> Vec<u8> {
    let mut v = XMP_HEADER.to_vec();
    v.extend_from_slice(xmp.as_bytes());
    v
}

struct Tiff<'a> {
    b: &'a mut [u8],
    le: bool,
}
impl Tiff<'_> {
    fn r16(&self, o: usize) -> Option<u16> {
        let s = self.b.get(o..o + 2)?;
        Some(if self.le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) })
    }
    fn r32(&self, o: usize) -> Option<u32> {
        let s = self.b.get(o..o + 4)?;
        let a = [s[0], s[1], s[2], s[3]];
        Some(if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) })
    }
    fn w16(&mut self, o: usize, v: u16) {
        let bytes = if self.le { v.to_le_bytes() } else { v.to_be_bytes() };
        if let Some(s) = self.b.get_mut(o..o + 2) {
            s.copy_from_slice(&bytes);
        }
    }
    fn w32(&mut self, o: usize, v: u32) {
        let bytes = if self.le { v.to_le_bytes() } else { v.to_be_bytes() };
        if let Some(s) = self.b.get_mut(o..o + 4) {
            s.copy_from_slice(&bytes);
        }
    }
    fn set(&mut self, typ: u16, e: usize, v: u32) {
        match typ {
            3 => self.w16(e + 8, v as u16),
            4 => self.w32(e + 8, v),
            _ => {}
        }
    }
}

/// Adatta l'EXIF di uno scatto sorgente al panorama: orientamento 1, nuove dimensioni,
/// miniatura (IFD1) scollegata perché mostrerebbe lo scatto originale e non il panorama.
pub fn sanitize_exif(payload: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut v = payload.to_vec();
    if v.len() < 14 || !v.starts_with(EXIF_HEADER) {
        return v;
    }
    let le = &v[6..8] == b"II";
    let mut t = Tiff { b: &mut v[6..], le };
    let Some(ifd0) = t.r32(4) else { return payload.to_vec() };
    let ifd0 = ifd0 as usize;
    let Some(n) = t.r16(ifd0) else { return payload.to_vec() };
    let mut exif_ifd = 0usize;
    for i in 0..n as usize {
        let e = ifd0 + 2 + i * 12;
        let (Some(tag), Some(typ)) = (t.r16(e), t.r16(e + 2)) else { break };
        match tag {
            0x0112 => t.set(typ, e, 1),
            0x0100 => t.set(typ, e, width),
            0x0101 => t.set(typ, e, height),
            0x8769 => exif_ifd = t.r32(e + 8).unwrap_or(0) as usize,
            _ => {}
        }
    }
    t.w32(ifd0 + 2 + n as usize * 12, 0);
    if exif_ifd > 0 {
        if let Some(n) = t.r16(exif_ifd) {
            for i in 0..n as usize {
                let e = exif_ifd + 2 + i * 12;
                let (Some(tag), Some(typ)) = (t.r16(e), t.r16(e + 2)) else { break };
                match tag {
                    0xA002 => t.set(typ, e, width),
                    0xA003 => t.set(typ, e, height),
                    _ => {}
                }
            }
        }
    }
    v
}

// ---------------------------------------------------------------------------
// Costruttore EXIF minimale (little endian)

#[derive(Default, Clone)]
pub struct ExifInput {
    pub make: Option<String>,
    pub model: Option<String>,
    pub software: Option<String>,
    pub date_time: Option<chrono::NaiveDateTime>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub focal_length: Option<f64>,
    pub focal_length_35: Option<u32>,
    pub gps: Option<(f64, f64, Option<f64>)>,
}

enum Val {
    Ascii(String),
    Byte(Vec<u8>),
    Short(Vec<u16>),
    Long(Vec<u32>),
    Rational(Vec<(u32, u32)>),
}
impl Val {
    fn typ(&self) -> u16 {
        match self {
            Val::Byte(_) => 1,
            Val::Ascii(_) => 2,
            Val::Short(_) => 3,
            Val::Long(_) => 4,
            Val::Rational(_) => 5,
        }
    }
    fn count(&self) -> u32 {
        match self {
            Val::Ascii(s) => s.len() as u32 + 1,
            Val::Byte(v) => v.len() as u32,
            Val::Short(v) => v.len() as u32,
            Val::Long(v) => v.len() as u32,
            Val::Rational(v) => v.len() as u32,
        }
    }
    fn bytes(&self) -> Vec<u8> {
        match self {
            Val::Ascii(s) => {
                let mut b = s.as_bytes().to_vec();
                b.push(0);
                b
            }
            Val::Byte(v) => v.clone(),
            Val::Short(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Val::Long(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            Val::Rational(v) => v.iter().flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat()).collect(),
        }
    }
}

pub fn build_exif(inp: &ExifInput) -> Vec<u8> {
    let dt = inp.date_time.map(|d| d.format("%Y:%m:%d %H:%M:%S").to_string());
    let mut ifd0: Vec<(u16, Val)> = Vec::new();
    if let Some(m) = &inp.make {
        ifd0.push((0x010F, Val::Ascii(m.clone())));
    }
    if let Some(m) = &inp.model {
        ifd0.push((0x0110, Val::Ascii(m.clone())));
    }
    ifd0.push((0x0112, Val::Short(vec![1])));
    if let Some(s) = &inp.software {
        ifd0.push((0x0131, Val::Ascii(s.clone())));
    }
    if let Some(d) = &dt {
        ifd0.push((0x0132, Val::Ascii(d.clone())));
    }
    let mut exif: Vec<(u16, Val)> = Vec::new();
    if let Some(d) = &dt {
        exif.push((0x9003, Val::Ascii(d.clone())));
        exif.push((0x9004, Val::Ascii(d.clone())));
    }
    if let Some(f) = inp.focal_length {
        exif.push((0x920A, Val::Rational(vec![((f * 100.0).round() as u32, 100)])));
    }
    if let Some(w) = inp.width {
        exif.push((0xA002, Val::Long(vec![w])));
    }
    if let Some(h) = inp.height {
        exif.push((0xA003, Val::Long(vec![h])));
    }
    if let Some(f) = inp.focal_length_35 {
        exif.push((0xA405, Val::Short(vec![f as u16])));
    }
    let gps = inp.gps.map(|(lat, lon, alt)| {
        let dms = |v: f64| {
            let v = v.abs();
            let d = v.floor();
            let m = ((v - d) * 60.0).floor();
            let s = (v - d - m / 60.0) * 3600.0;
            vec![(d as u32, 1), (m as u32, 1), ((s * 10000.0).round() as u32, 10000)]
        };
        let mut g = vec![
            (0x0000u16, Val::Byte(vec![2, 3, 0, 0])),
            (0x0001, Val::Ascii(if lat >= 0.0 { "N" } else { "S" }.into())),
            (0x0002, Val::Rational(dms(lat))),
            (0x0003, Val::Ascii(if lon >= 0.0 { "E" } else { "W" }.into())),
            (0x0004, Val::Rational(dms(lon))),
        ];
        if let Some(a) = alt {
            g.push((0x0005, Val::Byte(vec![if a < 0.0 { 1 } else { 0 }])));
            g.push((0x0006, Val::Rational(vec![((a.abs() * 100.0).round() as u32, 100)])));
        }
        g
    });
    ifd0.push((0x8769, Val::Long(vec![0])));
    if gps.is_some() {
        ifd0.push((0x8825, Val::Long(vec![0])));
    }
    ifd0.sort_by_key(|x| x.0);
    exif.sort_by_key(|x| x.0);
    let mut ifds = vec![ifd0, exif];
    if let Some(g) = gps {
        ifds.push(g);
    }
    let size = |ifd: &Vec<(u16, Val)>| {
        2 + ifd.len() * 12 + 4 + ifd.iter().map(|(_, v)| { let n = v.bytes().len(); if n > 4 { n + (n & 1) } else { 0 } }).sum::<usize>()
    };
    let mut offs = vec![8usize];
    for i in 1..ifds.len() {
        offs.push(offs[i - 1] + size(&ifds[i - 1]));
    }
    for (tag, v) in ifds[0].iter_mut() {
        if *tag == 0x8769 {
            *v = Val::Long(vec![offs[1] as u32]);
        }
        if *tag == 0x8825 {
            *v = Val::Long(vec![offs[2] as u32]);
        }
    }
    let total = offs[offs.len() - 1] + size(&ifds[ifds.len() - 1]);
    let mut t = vec![0u8; total];
    t[0..2].copy_from_slice(b"II");
    t[2..4].copy_from_slice(&42u16.to_le_bytes());
    t[4..8].copy_from_slice(&8u32.to_le_bytes());
    for (k, ifd) in ifds.iter().enumerate() {
        let mut p = offs[k];
        let mut extra = p + 2 + ifd.len() * 12 + 4;
        t[p..p + 2].copy_from_slice(&(ifd.len() as u16).to_le_bytes());
        p += 2;
        for (tag, v) in ifd {
            let b = v.bytes();
            t[p..p + 2].copy_from_slice(&tag.to_le_bytes());
            t[p + 2..p + 4].copy_from_slice(&v.typ().to_le_bytes());
            t[p + 4..p + 8].copy_from_slice(&v.count().to_le_bytes());
            if b.len() <= 4 {
                t[p + 8..p + 8 + b.len()].copy_from_slice(&b);
            } else {
                t[p + 8..p + 12].copy_from_slice(&(extra as u32).to_le_bytes());
                t[extra..extra + b.len()].copy_from_slice(&b);
                extra += b.len() + (b.len() & 1);
            }
            p += 12;
        }
    }
    let mut out = EXIF_HEADER.to_vec();
    out.extend(t);
    out
}
