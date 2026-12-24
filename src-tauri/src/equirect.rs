//! Operazioni sui panorami equirettangolari: correzione dell'orientamento (yaw/pitch/roll),
//! regolazioni colore, gestione dei panorami ritagliati, ridimensionamento.
//!
//! Le formule colore e di rotazione sono identiche a quelle dello shader del visualizzatore
//! (src/renderer/viewer/shader.ts), così l'esportazione corrisponde a ciò che si vede.
use crate::types::{Edits, PanoCrop};
use image::RgbImage;
use rayon::prelude::*;

fn srgb_to_lin(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}
fn lin_to_srgb(x: f32) -> f32 {
    if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// LUT per esposizione (EV, in luce lineare) e contrasto (attorno a 0,5).
fn tone_lut(e: &Edits) -> [f32; 256] {
    let mut lut = [0f32; 256];
    let gain = 2f32.powf(e.exposure as f32);
    for (i, v) in lut.iter_mut().enumerate() {
        let x = i as f32 / 255.0;
        let x = lin_to_srgb((srgb_to_lin(x) * gain).clamp(0.0, 1.0));
        *v = (x - 0.5) * (1.0 + e.contrast as f32) + 0.5;
    }
    lut
}

pub fn apply_color(img: &mut RgbImage, e: &Edits) {
    if !e.has_color() {
        return;
    }
    let lut = tone_lut(e);
    let sat = 1.0 + e.saturation as f32;
    img.as_mut().par_chunks_mut(3).for_each(|p| {
        let r = lut[p[0] as usize];
        let g = lut[p[1] as usize];
        let b = lut[p[2] as usize];
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        for (c, v) in [r, g, b].into_iter().enumerate() {
            p[c] = ((l + (v - l) * sat).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    });
}

/// Matrice di rotazione M (righe) tale che direzione_sorgente = M · direzione_vista.
/// M = Ry(yaw) · Rx(pitch) · Rz(roll), assi: x est, y alto, z nord.
pub fn rotation_matrix(e: &Edits) -> [[f64; 3]; 3] {
    let (sy, cy) = e.yaw.to_radians().sin_cos();
    let (sp, cp) = e.pitch.to_radians().sin_cos();
    let (sr, cr) = e.roll.to_radians().sin_cos();
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let rz = [[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]];
    mul(&mul(&ry, &rx), &rz)
}

fn mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                r[i][j] += a[i][k] * b[k][j];
            }
        }
    }
    r
}

/// Applica rotazione e colore. Se c'è solo yaw su un panorama a larghezza piena, è uno
/// scorrimento circolare esatto; altrimenti ricampiona con interpolazione bilineare.
pub fn apply_edits(img: &RgbImage, crop: &PanoCrop, e: &Edits) -> (RgbImage, PanoCrop) {
    let (mut out, crop2) = if !e.has_rotation() {
        (img.clone(), *crop)
    } else if e.pitch == 0.0 && e.roll == 0.0 && crop.crop_w == crop.full_w {
        (shift_yaw(img, e.yaw), *crop)
    } else {
        rotate(img, crop, e)
    };
    apply_color(&mut out, e);
    (out, crop2)
}

fn shift_yaw(img: &RgbImage, yaw: f64) -> RgbImage {
    let w = img.width() as usize;
    let shift = ((yaw / 360.0 * w as f64).round() as isize).rem_euclid(w as isize) as usize;
    let mut out = RgbImage::new(img.width(), img.height());
    let src = img.as_raw();
    out.as_mut().par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        let s = &src[y * w * 3..(y + 1) * w * 3];
        // pixel di uscita x campiona la sorgente a x + shift
        let k = shift * 3;
        row[..w * 3 - k].copy_from_slice(&s[k..]);
        row[w * 3 - k..].copy_from_slice(&s[..k]);
    });
    out
}

fn rotate(img: &RgbImage, crop: &PanoCrop, e: &Edits) -> (RgbImage, PanoCrop) {
    let m = rotation_matrix(e);
    let (fw, fh) = (crop.full_w as usize, crop.full_h as usize);
    let (sw, sh) = (img.width() as usize, img.height() as usize);
    let src = img.as_raw();
    let mut out = RgbImage::new(fw as u32, fh as u32);
    out.as_mut().par_chunks_mut(fw * 3).enumerate().for_each(|(y, row)| {
        let lat = (90.0 - (y as f64 + 0.5) / fh as f64 * 180.0).to_radians();
        let (sl, cl) = lat.sin_cos();
        for x in 0..fw {
            let lon = ((x as f64 + 0.5) / fw as f64 * 360.0 - 180.0).to_radians();
            let (so, co) = lon.sin_cos();
            let d = [cl * so, sl, cl * co];
            let s = [
                m[0][0] * d[0] + m[0][1] * d[1] + m[0][2] * d[2],
                m[1][0] * d[0] + m[1][1] * d[1] + m[1][2] * d[2],
                m[2][0] * d[0] + m[2][1] * d[1] + m[2][2] * d[2],
            ];
            let slon = s[0].atan2(s[2]).to_degrees();
            let slat = s[1].clamp(-1.0, 1.0).asin().to_degrees();
            // coordinate nel panorama completo, poi nel ritaglio
            let fx = (slon + 180.0) / 360.0 * fw as f64 - 0.5 - crop.left as f64;
            let fy = (90.0 - slat) / 180.0 * fh as f64 - 0.5 - crop.top as f64;
            let fx = if crop.crop_w == crop.full_w { fx.rem_euclid(sw as f64) } else { fx };
            if fx < 0.0 || fy < -0.5 || fx > sw as f64 - 1.0 + 0.999 || fy > sh as f64 - 0.5 {
                continue;
            }
            let fy = fy.clamp(0.0, sh as f64 - 1.0);
            let x0 = fx.floor() as usize % sw;
            let x1 = (x0 + 1) % sw;
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let (tx, ty) = ((fx - fx.floor()) as f32, (fy - y0 as f64) as f32);
            for c in 0..3 {
                let p = |xx: usize, yy: usize| src[(yy * sw + xx) * 3 + c] as f32;
                let a = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * tx;
                let b = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * tx;
                row[x * 3 + c] = (a + (b - a) * ty + 0.5) as u8;
            }
        }
    });
    (out, PanoCrop::full(fw as u32, fh as u32))
}

/// Porta un panorama ritagliato a 360x180 completo (zone mancanti in nero).
pub fn pad_to_full(img: &RgbImage, crop: &PanoCrop) -> (RgbImage, PanoCrop) {
    if crop.is_full() && img.width() == crop.full_w {
        return (img.clone(), *crop);
    }
    let mut out = RgbImage::new(crop.full_w, crop.full_h);
    for y in 0..img.height() {
        let ty = y + crop.top;
        if ty >= crop.full_h {
            break;
        }
        for x in 0..img.width() {
            let tx = (x + crop.left) % crop.full_w;
            out.put_pixel(tx, ty, *img.get_pixel(x, y));
        }
    }
    (out, PanoCrop::full(crop.full_w, crop.full_h))
}

/// Ridimensiona mantenendo coerente il crop GPano.
pub fn resize_pano(img: &RgbImage, crop: &PanoCrop, new_full_w: u32) -> (RgbImage, PanoCrop) {
    if new_full_w >= crop.full_w {
        return (img.clone(), *crop);
    }
    let s = new_full_w as f64 / crop.full_w as f64;
    let nw = ((img.width() as f64 * s).round() as u32).max(1);
    let nh = ((img.height() as f64 * s).round() as u32).max(1);
    let out = crate::imageio::resize(img, nw, nh);
    (out, crop.scaled_to(nw, nh))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yaw_shift_matches_rotation() {
        let mut img = RgbImage::new(360, 180);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgb([(x % 256) as u8, (y * 2 % 256) as u8, ((x * 7 + y) % 256) as u8]);
        }
        let crop = PanoCrop::full(360, 180);
        let e = Edits { yaw: 30.0, ..Default::default() };
        let a = shift_yaw(&img, 30.0);
        let (b, _) = rotate(&img, &crop, &e);
        // colonna 0 dell'uscita = colonna 30 della sorgente
        assert_eq!(a.get_pixel(0, 90), img.get_pixel(30, 90));
        let mut diff = 0u64;
        for y in 20..160 {
            for x in 0..360 {
                diff += (a.get_pixel(x, y)[0] as i32 - b.get_pixel(x, y)[0] as i32).unsigned_abs() as u64;
            }
        }
        assert!(diff as f64 / (140.0 * 360.0) < 3.0, "diff {}", diff);
    }
    #[test]
    fn color_identity() {
        let mut img = RgbImage::from_pixel(4, 4, image::Rgb([10, 128, 250]));
        apply_color(&mut img, &Edits { exposure: 0.0, contrast: 0.0, saturation: 0.0, ..Default::default() });
        assert_eq!(img.get_pixel(0, 0), &image::Rgb([10, 128, 250]));
        apply_color(&mut img, &Edits { exposure: 1.0, ..Default::default() });
        assert!(img.get_pixel(0, 0)[1] > 160);
    }
}
