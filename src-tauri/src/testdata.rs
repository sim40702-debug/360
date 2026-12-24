//! Generatore di dati di test: un "mondo" sintetico equirettangolare ripreso con le pose
//! di una sfera DJI (Mini 4 Pro), con EXIF e XMP drone-dji realistici. Permette di provare
//! importazione e assemblaggio senza drone, confrontando il risultato con la verità nota.
use crate::imageio;
use crate::jpegmeta::{build_exif, xmp_segment, ExifInput};
use crate::stitch::camera::{lonlat, Camera};
use anyhow::Result;
use image::RgbImage;
use rayon::prelude::*;
use std::path::Path;

fn hash(x: i64, y: i64, s: u64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ (y as u64).wrapping_mul(0xC2B2AE3D27D4EB4F) ^ s.wrapping_mul(0x165667B19E3779F9);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 32;
    (h & 0xFFFFFF) as f32 / 16777216.0
}

/// Rumore di valore periodico in x (per l'avvolgimento a 360°).
fn vnoise(x: f32, y: f32, period: i64, seed: u64) -> f32 {
    let xi = x.floor() as i64;
    let yi = y.floor() as i64;
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let w = |a: i64| a.rem_euclid(period);
    let a = hash(w(xi), yi, seed);
    let b = hash(w(xi + 1), yi, seed);
    let c = hash(w(xi), yi + 1, seed);
    let d = hash(w(xi + 1), yi + 1, seed);
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

fn fbm(u: f32, v: f32, base: i64, oct: u32, seed: u64) -> f32 {
    let (mut s, mut amp, mut f, mut norm) = (0.0, 1.0, base, 0.0);
    for o in 0..oct {
        s += amp * vnoise(u * f as f32, v * f as f32, f, seed + o as u64);
        norm += amp;
        amp *= 0.55;
        f *= 2;
    }
    s / norm
}

/// Mondo sintetico equirettangolare W x W/2: cielo con nuvole, montagne, campi, strade, edifici.
pub fn make_world(w: u32) -> RgbImage {
    let h = w / 2;
    let mut img = RgbImage::new(w, h);
    let wf = w as f32;
    img.as_mut().par_chunks_mut((w * 3) as usize).enumerate().for_each(|(y, row)| {
        let lat = 90.0 - (y as f32 + 0.5) / h as f32 * 180.0;
        for x in 0..w as usize {
            let u = x as f32 / wf;
            let v = y as f32 / wf;
            let ridge = 4.0 + 7.0 * fbm(u, 0.0, 6, 5, 11);
            let col: [f32; 3] = if lat > ridge {
                let t = (lat / 90.0).clamp(0.0, 1.0);
                let base = [110.0 + 60.0 * (1.0 - t), 160.0 + 40.0 * (1.0 - t), 235.0];
                let cl = ((fbm(u * 1.5, v * 3.0, 8, 6, 21) - 0.5) * 3.0).clamp(0.0, 1.0);
                let detail = fbm(u, v, 256, 3, 22) * 25.0;
                [base[0] + (240.0 - base[0]) * cl + detail * cl, base[1] + (240.0 - base[1]) * cl + detail * cl, base[2] + (245.0 - base[2]) * cl]
            } else if lat > 0.0 {
                let n = fbm(u, v, 128, 5, 31);
                let rock = fbm(u, v, 512, 3, 32);
                [70.0 + 60.0 * n + 40.0 * rock, 80.0 + 50.0 * n + 30.0 * rock, 85.0 + 40.0 * n + 20.0 * rock]
            } else {
                // terreno: campi (celle), strade, edifici, texture fine
                let cells = 48i64;
                let cx = (u * cells as f32).floor() as i64;
                let cy = (v * cells as f32 * 2.0).floor() as i64;
                let k = hash(cx.rem_euclid(cells), cy, 41);
                let palette = [[96.0, 140.0, 60.0], [150.0, 160.0, 80.0], [120.0, 100.0, 70.0], [70.0, 115.0, 55.0], [180.0, 170.0, 120.0], [140.0, 80.0, 60.0]];
                let mut c = palette[(k * 6.0) as usize % 6];
                let fine = fbm(u, v, 1024, 3, 42) - 0.5;
                let mid = fbm(u, v, 256, 3, 43) - 0.5;
                for ch in 0..3 {
                    c[ch] += fine * 70.0 + mid * 50.0;
                }
                let fu = (u * cells as f32).fract();
                let fv = (v * cells as f32 * 2.0).fract();
                if fu < 0.04 || fv < 0.06 {
                    c = [60.0 + fine * 40.0, 60.0 + fine * 40.0, 65.0 + fine * 40.0];
                }
                if k > 0.8 && (0.3..0.7).contains(&fu) && (0.3..0.75).contains(&fv) {
                    let roof = hash(cx, cy, 44);
                    c = [150.0 + 90.0 * roof, 60.0 + 50.0 * roof, 50.0];
                    if ((fu * 40.0) as i32 + (fv * 40.0) as i32) % 2 == 0 {
                        c = [c[0] * 0.8, c[1] * 0.8, c[2] * 0.8];
                    }
                }
                c
            };
            for c in 0..3 {
                row[x * 3 + c] = col[c].clamp(0.0, 255.0) as u8;
            }
        }
    });
    img
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

/// Pose di una sfera DJI simulata: 8 a 0°, 8 a -35°, 8 a -65°, 2 al nadir.
pub fn sphere_poses(heading: f64) -> Vec<Pose> {
    let mut v = Vec::new();
    for i in 0..8 {
        v.push(Pose { yaw: heading + i as f64 * 45.0, pitch: 0.0, roll: 0.0 });
    }
    for i in 0..8 {
        v.push(Pose { yaw: heading + 22.5 + i as f64 * 45.0, pitch: -35.0, roll: 0.0 });
    }
    for i in 0..8 {
        v.push(Pose { yaw: heading + i as f64 * 45.0, pitch: -65.0, roll: 0.0 });
    }
    v.push(Pose { yaw: heading, pitch: -90.0, roll: 0.0 });
    v.push(Pose { yaw: heading + 90.0, pitch: -90.0, roll: 0.0 });
    v.iter_mut().for_each(|p| p.yaw = (p.yaw + 180.0).rem_euclid(360.0) - 180.0);
    v
}

/// Ripresa prospettica del mondo con vignettatura ed esposizione variabile.
pub fn render_shot(world: &RgbImage, w: u32, h: u32, focal35: f64, p: Pose, exposure: f32) -> RgbImage {
    let cam = Camera::from_ypr(w as f64, h as f64, focal35, p.yaw, p.pitch, p.roll);
    let (ww, wh) = (world.width() as f64, world.height() as f64);
    let src = world.as_raw();
    let mut out = RgbImage::new(w, h);
    out.as_mut().par_chunks_mut((w * 3) as usize).enumerate().for_each(|(y, row)| {
        for x in 0..w as usize {
            let d = cam.ray(x as f64, y as f64);
            let (lon, lat) = lonlat(&d);
            let fx = ((lon + 180.0) / 360.0 * ww - 0.5).rem_euclid(ww);
            let fy = ((90.0 - lat) / 180.0 * wh - 0.5).clamp(0.0, wh - 1.001);
            let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
            let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
            let x1 = (x0 + 1) % world.width() as usize;
            let y1 = (y0 + 1).min(world.height() as usize - 1);
            let nx = (x as f32 - w as f32 / 2.0) / (w as f32 / 2.0);
            let ny = (y as f32 - h as f32 / 2.0) / (h as f32 / 2.0);
            let vig = 1.0 - 0.18 * (nx * nx + ny * ny) / 2.0;
            for c in 0..3 {
                let s = |xx: usize, yy: usize| src[(yy * world.width() as usize + xx) * 3 + c] as f32;
                let a = s(x0, y0) + (s(x1, y0) - s(x0, y0)) * tx;
                let b = s(x0, y1) + (s(x1, y1) - s(x0, y1)) * tx;
                row[x * 3 + c] = ((a + (b - a) * ty) * exposure * vig).clamp(0.0, 255.0) as u8;
            }
        }
    });
    out
}

pub fn dji_xmp(p: Pose, flight_yaw: f64, alt: f64) -> String {
    format!(
        r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="DJI Meta Data" xmlns:tiff="http://ns.adobe.com/tiff/1.0/" xmlns:drone-dji="http://www.dji.com/drone-dji/1.0/" tiff:Make="DJI" tiff:Model="FC8482" drone-dji:AbsoluteAltitude="{alt:+.2}" drone-dji:RelativeAltitude="+80.00" drone-dji:GimbalRollDegree="{:+.2}" drone-dji:GimbalYawDegree="{:+.2}" drone-dji:GimbalPitchDegree="{:+.2}" drone-dji:FlightRollDegree="+0.40" drone-dji:FlightYawDegree="{flight_yaw:+.2}" drone-dji:FlightPitchDegree="-1.20"></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>"#,
        p.roll, p.yaw, p.pitch
    )
}

pub struct ShotSpec {
    pub w: u32,
    pub h: u32,
    pub focal35: f64,
    /// errore (gradi) aggiunto ai metadati scritti rispetto alla posa reale
    pub meta_noise: f64,
    pub exposure_jitter: f32,
}

/// Scrive un set Sphere in `dir`. Restituisce le pose reali.
pub fn write_sphere_set(world: &RgbImage, dir: &Path, spec: &ShotSpec, skip: &[usize], seed: u64) -> Result<Vec<Pose>> {
    std::fs::create_dir_all(dir)?;
    let poses = sphere_poses(17.0);
    let base = chrono::NaiveDate::from_ymd_opt(2026, 6, 14).unwrap().and_hms_opt(18, 32, 5).unwrap();
    poses.par_iter().enumerate().try_for_each(|(i, p)| -> Result<()> {
        if skip.contains(&i) {
            return Ok(());
        }
        let n = |k: u64| (hash(i as i64, k as i64, seed) as f64 - 0.5) * 2.0;
        let exp = 1.0 + spec.exposure_jitter * n(1) as f32;
        let img = render_shot(world, spec.w, spec.h, spec.focal35, *p, exp);
        let written = Pose { yaw: p.yaw + spec.meta_noise * n(2), pitch: p.pitch + spec.meta_noise * 0.6 * n(3), roll: spec.meta_noise * 0.4 * n(4) };
        let exif = build_exif(&ExifInput {
            make: Some("DJI".into()),
            model: Some("FC8482".into()),
            software: Some("10.01.33.47".into()),
            date_time: Some(base + chrono::Duration::seconds(i as i64 * 2)),
            width: Some(spec.w),
            height: Some(spec.h),
            focal_length: Some(6.72),
            focal_length_35: Some(spec.focal35 as u32),
            gps: Some((46.0037, 8.9511, Some(352.4))),
        });
        let xmp = dji_xmp(written, 17.0, 352.4);
        let jpg = imageio::encode_jpeg(&img, 90, &[exif, xmp_segment(&xmp)])?;
        std::fs::write(dir.join(format!("DJI_{:04}.JPG", i + 1)), jpg)?;
        Ok(())
    })?;
    Ok(poses)
}
