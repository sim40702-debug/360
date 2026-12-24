//! Metadati spaziali per video 360° in MP4:
//! - Spherical Video V1 (box `uuid` con XML GSpherical nella traccia video) — YouTube, VLC, ecc.
//! - Spherical Video V2 (box `st3d` + `sv3d` nella sample entry avc1/hvc1) — standard attuale.
use anyhow::{anyhow, bail, Result};

const SPHERICAL_UUID: [u8; 16] = [0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93, 0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd];
const CONTAINERS: &[&[u8; 4]] = &[b"moov", b"trak", b"mdia", b"minf", b"stbl"];

pub fn spherical_v1_xml() -> String {
    "<?xml version=\"1.0\"?><rdf:SphericalVideo xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:GSpherical=\"http://ns.google.com/videos/1.0/spherical/\"><GSpherical:Spherical>true</GSpherical:Spherical><GSpherical:Stitched>true</GSpherical:Stitched><GSpherical:StitchingSoftware>DJI Sphere Studio</GSpherical:StitchingSoftware><GSpherical:ProjectionType>equirectangular</GSpherical:ProjectionType></rdf:SphericalVideo>".into()
}

fn rd32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn box_(typ: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut v = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(typ);
    v.extend_from_slice(payload);
    v
}
fn full_box(typ: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; 4];
    p.extend_from_slice(payload);
    box_(typ, &p)
}

pub fn v2_boxes() -> Vec<u8> {
    let st3d = full_box(b"st3d", &[0]); // mono
    let mut svhd_p = b"DJI Sphere Studio".to_vec();
    svhd_p.push(0);
    let svhd = full_box(b"svhd", &svhd_p);
    let prhd = full_box(b"prhd", &[0u8; 12]); // yaw, pitch, roll = 0
    let equi = full_box(b"equi", &[0u8; 16]); // bordi = 0
    let proj = box_(b"proj", &[prhd, equi].concat());
    let sv3d = box_(b"sv3d", &[svhd, proj].concat());
    [st3d, sv3d].concat()
}

struct Bx {
    start: usize,
    size: usize,
    typ: [u8; 4],
    header: usize,
}

fn children(b: &[u8], start: usize, end: usize) -> Result<Vec<Bx>> {
    let mut out = Vec::new();
    let mut p = start;
    while p + 8 <= end {
        let mut size = rd32(b, p) as usize;
        let typ = [b[p + 4], b[p + 5], b[p + 6], b[p + 7]];
        let mut header = 8;
        if size == 1 {
            size = u64::from_be_bytes(b[p + 8..p + 16].try_into()?) as usize;
            header = 16;
        } else if size == 0 {
            size = end - p;
        }
        if size < header || p + size > end {
            bail!("box MP4 non valido");
        }
        out.push(Bx { start: p, size, typ, header });
        p += size;
    }
    Ok(out)
}

/// Inserisce i metadati sferici (V1 e V2) nella prima traccia video. Gestisce sia `moov`
/// prima che dopo `mdat` aggiornando gli offset dei chunk (stco/co64) quando necessario.
pub fn inject_spherical(mp4: &[u8]) -> Result<Vec<u8>> {
    let top = children(mp4, 0, mp4.len())?;
    let moov = top.iter().find(|b| &b.typ == b"moov").ok_or_else(|| anyhow!("moov mancante"))?;
    let mdat_pos = top.iter().find(|b| &b.typ == b"mdat").map(|b| b.start).unwrap_or(usize::MAX);
    let moov_bytes = &mp4[moov.start..moov.start + moov.size];
    let (new_moov, _) = rewrite(moov_bytes, b"moov", 0)?;
    let delta = new_moov.len() as i64 - moov.size as i64;
    let mut new_moov = new_moov;
    if moov.start < mdat_pos && delta != 0 {
        shift_chunk_offsets(&mut new_moov, delta)?;
    }
    let mut out = Vec::with_capacity(mp4.len() + delta as usize);
    out.extend_from_slice(&mp4[..moov.start]);
    out.extend_from_slice(&new_moov);
    out.extend_from_slice(&mp4[moov.start + moov.size..]);
    Ok(out)
}

/// Riscrive ricorsivamente un box container; restituisce (nuovi byte, è_traccia_video).
fn rewrite(b: &[u8], typ: &[u8; 4], depth: usize) -> Result<(Vec<u8>, bool)> {
    let hdr = 8;
    let kids = children(b, hdr, b.len())?;
    let is_video_trak = typ == b"trak" && is_video(b);
    let mut body = Vec::new();
    let mut done_v2 = false;
    for k in &kids {
        let kb = &b[k.start..k.start + k.size];
        if CONTAINERS.contains(&&k.typ) && (typ != b"moov" || &k.typ == b"trak") {
            if &k.typ == b"trak" && !is_video(kb) {
                body.extend_from_slice(kb);
                continue;
            }
            let (nb, _) = rewrite(kb, &k.typ, depth + 1)?;
            body.extend_from_slice(&nb);
        } else if &k.typ == b"stsd" && !done_v2 {
            body.extend_from_slice(&rewrite_stsd(kb)?);
            done_v2 = true;
        } else if &k.typ == b"uuid" && kb.len() >= 24 && kb[8..24] == SPHERICAL_UUID {
            // metadati V1 preesistenti: verranno sostituiti
        } else {
            body.extend_from_slice(kb);
        }
    }
    if is_video_trak {
        let mut p = SPHERICAL_UUID.to_vec();
        p.extend_from_slice(spherical_v1_xml().as_bytes());
        body.extend_from_slice(&box_(b"uuid", &p));
    }
    let _ = depth;
    Ok((box_(typ, &body), is_video_trak))
}

fn is_video(trak: &[u8]) -> bool {
    trak.windows(16).any(|w| &w[0..4] == b"hdlr" && &w[12..16] == b"vide")
}

fn rewrite_stsd(stsd: &[u8]) -> Result<Vec<u8>> {
    // fullbox (4) + entry_count (4), poi le sample entry
    let mut body = stsd[8..16].to_vec();
    for e in children(stsd, 16, stsd.len())? {
        let eb = &stsd[e.start..e.start + e.size];
        if [b"avc1", b"avc3", b"hvc1", b"hev1"].contains(&&e.typ) {
            // VisualSampleEntry: 8 header + 78 byte fissi, poi box figli
            let fixed = e.header + 78;
            let mut nb = eb[e.header..fixed].to_vec();
            for c in children(eb, fixed, eb.len())? {
                if &c.typ != b"st3d" && &c.typ != b"sv3d" {
                    nb.extend_from_slice(&eb[c.start..c.start + c.size]);
                }
            }
            nb.extend_from_slice(&v2_boxes());
            body.extend_from_slice(&box_(&e.typ, &nb));
        } else {
            body.extend_from_slice(eb);
        }
    }
    Ok(box_(b"stsd", &body))
}

fn shift_chunk_offsets(moov: &mut [u8], delta: i64) -> Result<()> {
    let mut i = 0;
    while i + 16 <= moov.len() {
        let t = &moov[i + 4..i + 8];
        if t == b"stco" || t == b"co64" {
            let size = rd32(moov, i) as usize;
            let n = rd32(moov, i + 12) as usize;
            let wide = t == b"co64";
            for k in 0..n {
                let o = i + 16 + k * if wide { 8 } else { 4 };
                if wide {
                    let v = u64::from_be_bytes(moov[o..o + 8].try_into()?) as i64 + delta;
                    moov[o..o + 8].copy_from_slice(&(v as u64).to_be_bytes());
                } else {
                    let v = rd32(moov, o) as i64 + delta;
                    moov[o..o + 4].copy_from_slice(&(v as u32).to_be_bytes());
                }
            }
            i += size.max(8);
            continue;
        }
        i += 1;
    }
    Ok(())
}

/// Verifica la presenza dei metadati (per i test e il controllo post-esportazione).
pub fn has_spherical(mp4: &[u8]) -> (bool, bool) {
    let find = |needle: &[u8]| mp4.windows(needle.len()).any(|w| w == needle);
    let v1 = find(&SPHERICAL_UUID) && find(b"GSpherical:Stitched");
    let v2 = mp4.windows(4).any(|w| w == b"sv3d") && mp4.windows(4).any(|w| w == b"equi");
    (v1, v2)
}
