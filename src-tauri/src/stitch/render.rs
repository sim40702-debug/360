//! Compensazione dell'esposizione, fusione degli scatti nell'equirettangolare e ricostruzione delle zone scoperte.
use super::camera::{dir, Camera};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub struct RenderImg<'a> {
    pub rgb: &'a [u8],
    pub w: usize,
    pub h: usize,
    pub cam: Camera,
    pub gain: [f32; 3],
}

#[inline]
fn sample_rgb(img: &[u8], w: usize, x: f64, y: f64) -> [f32; 3] {
    let x0 = x as usize;
    let y0 = y as usize;
    let fx = (x - x0 as f64) as f32;
    let fy = (y - y0 as f64) as f32;
    let i = (y0 * w + x0) * 3;
    let j = i + w * 3;
    let mut out = [0f32; 3];
    for c in 0..3 {
        let a = img[i + c] as f32 + (img[i + 3 + c] as f32 - img[i + c] as f32) * fx;
        let b = img[j + c] as f32 + (img[j + 3 + c] as f32 - img[j + c] as f32) * fx;
        out[c] = a + (b - a) * fy;
    }
    out
}

/// Guadagni per canale (modello di OpenCV GainCompensator) da immagini a bassa risoluzione.
pub fn compute_gains(imgs: &[(&[u8], usize, usize, Camera)]) -> Vec<[f32; 3]> {
    let n = imgs.len();
    let (gw, gh) = (720usize, 360usize);
    // somme per coppia: count, somma i in overlap(i,j) per canale
    let pair = (0..gh)
        .into_par_iter()
        .map(|j| {
            let mut cnt = vec![0f64; n * n];
            let mut sum = vec![0f64; n * n * 3];
            let lat = 90.0 - (j as f64 + 0.5) * 0.5;
            let mut hits: Vec<(usize, [f32; 3])> = Vec::with_capacity(8);
            for i in 0..gw {
                let d = dir((i as f64 + 0.5) * 0.5 - 180.0, lat);
                hits.clear();
                for (k, (rgb, w, _h, cam)) in imgs.iter().enumerate() {
                    if let Some((px, py)) = cam.project(&d) {
                        if cam.inside(px, py, 1.0) && cam.weight(px, py) > 0.08 {
                            let v = sample_rgb(rgb, *w, px, py);
                            if v.iter().all(|&c| c > 4.0 && c < 250.0) {
                                hits.push((k, v));
                            }
                        }
                    }
                }
                for a in 0..hits.len() {
                    for b in 0..hits.len() {
                        if a == b {
                            continue;
                        }
                        let (ka, va) = hits[a];
                        let kb = hits[b].0;
                        cnt[ka * n + kb] += 1.0;
                        for c in 0..3 {
                            sum[(ka * n + kb) * 3 + c] += va[c] as f64;
                        }
                    }
                }
            }
            (cnt, sum)
        })
        .reduce(
            || (vec![0f64; n * n], vec![0f64; n * n * 3]),
            |mut a, b| {
                for i in 0..a.0.len() {
                    a.0[i] += b.0[i];
                }
                for i in 0..a.1.len() {
                    a.1[i] += b.1[i];
                }
                a
            },
        );
    let (cnt, sum) = pair;
    let (sn, sg) = (10.0f64, 0.1f64);
    let mut gains = vec![[1f32; 3]; n];
    for c in 0..3 {
        let mut a = vec![0f64; n * n];
        let mut b = vec![0f64; n];
        for i in 0..n {
            a[i * n + i] += 1e-6;
            for j in 0..n {
                let nij = cnt[i * n + j];
                if nij < 20.0 || i == j {
                    continue;
                }
                let iij = sum[(i * n + j) * 3 + c] / nij;
                let iji = sum[(j * n + i) * 3 + c] / cnt[j * n + i].max(1.0);
                a[i * n + i] += nij * (iij * iij / (sn * sn) + 1.0 / (sg * sg));
                a[i * n + j] -= nij * iij * iji / (sn * sn);
                b[i] += nij / (sg * sg);
            }
            if b[i] == 0.0 {
                a[i * n + i] = 1.0;
                b[i] = 1.0;
            }
        }
        if let Some(x) = solve(a, b, n) {
            for i in 0..n {
                gains[i][c] = x[i].clamp(0.5, 2.0) as f32;
            }
        }
    }
    gains
}

/// Eliminazione di Gauss con pivot parziale.
fn solve(mut a: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let piv = (col..n).max_by(|&x, &y| a[x * n + col].abs().partial_cmp(&a[y * n + col].abs()).unwrap())?;
        if a[piv * n + col].abs() < 1e-12 {
            return None;
        }
        if piv != col {
            for k in 0..n {
                a.swap(col * n + k, piv * n + k);
            }
            b.swap(col, piv);
        }
        for r in col + 1..n {
            let f = a[r * n + col] / a[col * n + col];
            if f == 0.0 {
                continue;
            }
            for k in col..n {
                a[r * n + k] -= f * a[col * n + k];
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = vec![0f64; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[i * n + k] * x[k];
        }
        x[i] = s / a[i * n + i];
    }
    Some(x)
}

/// Fusione pesata (feathering con esponente `sharpness`). Restituisce RGB e maschera di copertura.
pub fn blend(imgs: &[RenderImg], out_w: usize, sharpness: f64, progress: &(dyn Fn(f64) + Sync), cancel: &AtomicBool) -> Option<(Vec<u8>, Vec<u8>)> {
    let out_h = out_w / 2;
    let ranges: Vec<_> = imgs.iter().map(|im| im.cam.bounds(1.0).grid_range(out_w, out_h)).collect();
    let (sin_lon, cos_lon): (Vec<f64>, Vec<f64>) = (0..out_w)
        .map(|i| (((i as f64 + 0.5) / out_w as f64 * 360.0 - 180.0).to_radians()).sin_cos())
        .unzip();
    let mut out = vec![0u8; out_w * out_h * 3];
    let mut mask = vec![0u8; out_w * out_h];
    let done = AtomicUsize::new(0);
    let p = sharpness.clamp(1.0, 8.0);
    out.par_chunks_mut(out_w * 3).zip(mask.par_chunks_mut(out_w)).enumerate().for_each(|(j, (row, mrow))| {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let lat = (90.0 - (j as f64 + 0.5) / out_h as f64 * 180.0).to_radians();
        let (sl, cl) = lat.sin_cos();
        let mut acc = vec![0f32; out_w * 4];
        for (k, im) in imgs.iter().enumerate() {
            let (r0, r1, c0, nc) = ranges[k];
            if j < r0 || j >= r1 {
                continue;
            }
            for q in 0..nc {
                let i = (c0 + q as isize).rem_euclid(out_w as isize) as usize;
                let d = [cl * sin_lon[i], sl, cl * cos_lon[i]];
                if let Some((px, py)) = im.cam.project(&d) {
                    if im.cam.inside(px, py, 0.5) {
                        let w = im.cam.weight(px, py);
                        if w <= 0.0 {
                            continue;
                        }
                        let w = w.powf(p) as f32;
                        let v = sample_rgb(im.rgb, im.w, px, py);
                        let a = &mut acc[i * 4..i * 4 + 4];
                        a[0] += v[0] * im.gain[0] * w;
                        a[1] += v[1] * im.gain[1] * w;
                        a[2] += v[2] * im.gain[2] * w;
                        a[3] += w;
                    }
                }
            }
        }
        for i in 0..out_w {
            let a = &acc[i * 4..i * 4 + 4];
            if a[3] > 0.0 {
                for c in 0..3 {
                    row[i * 3 + c] = (a[c] / a[3]).round().clamp(0.0, 255.0) as u8;
                }
                mrow[i] = 1;
            }
        }
        let d = done.fetch_add(1, Ordering::Relaxed);
        if d % 64 == 0 {
            progress(d as f64 / out_h as f64);
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    Some((out, mask))
}

/// Ricostruzione delle calotte polari scoperte (tipicamente il cielo sopra la fila più alta)
/// con una sfumatura dai colori del bordo verso un colore medio, sfocata progressivamente.
pub fn fill_poles(rgb: &mut [u8], mask: &mut [u8], w: usize, h: usize) {
    for top in [true, false] {
        // t[x] = numero di righe scoperte dal polo nella colonna x
        let t: Vec<usize> = (0..w)
            .map(|x| {
                let mut n = 0;
                while n < h / 2 {
                    let y = if top { n } else { h - 1 - n };
                    if mask[y * w + x] != 0 {
                        break;
                    }
                    n += 1;
                }
                n
            })
            .collect();
        let tmax = *t.iter().max().unwrap_or(&0);
        if tmax == 0 {
            continue;
        }
        // colore di bordo per colonna (media di qualche riga coperta)
        let mut edge = vec![[0f32; 3]; w];
        for x in 0..w {
            let mut s = [0f32; 3];
            let mut c = 0f32;
            for k in 0..8 {
                let n = t[x] + k;
                if n >= h / 2 {
                    break;
                }
                let y = if top { n } else { h - 1 - n };
                if mask[y * w + x] != 0 {
                    for ch in 0..3 {
                        s[ch] += rgb[(y * w + x) * 3 + ch] as f32;
                    }
                    c += 1.0;
                }
            }
            if c > 0.0 {
                edge[x] = [s[0] / c, s[1] / c, s[2] / c];
            }
        }
        let edge = circ_blur3(&circ_blur3(&edge, w / 100 + 1), w / 100 + 1);
        let mut pole = [0f32; 3];
        for e in &edge {
            for ch in 0..3 {
                pole[ch] += e[ch] / w as f32;
            }
        }
        let tmean = t.iter().sum::<usize>() as f32 / w as f32;
        for n in 0..tmax {
            let y = if top { n } else { h - 1 - n };
            let row: Vec<[f32; 3]> = (0..w)
                .map(|x| {
                    let s = if t[x] == 0 { 0.0 } else { (1.0 - n as f32 / t[x] as f32).clamp(0.0, 1.0) };
                    let s = s * s * (3.0 - 2.0 * s);
                    let e = edge[x];
                    [e[0] + (pole[0] - e[0]) * s, e[1] + (pole[1] - e[1]) * s, e[2] + (pole[2] - e[2]) * s]
                })
                .collect();
            let srow = (1.0 - n as f32 / tmean.max(1.0)).clamp(0.0, 1.0);
            let radius = (srow * w as f32 / 8.0) as usize;
            let row = if radius > 1 { circ_blur3(&circ_blur3(&row, radius / 2 + 1), radius / 2 + 1) } else { row };
            for x in 0..w {
                let k = y * w + x;
                if mask[k] == 0 {
                    for ch in 0..3 {
                        rgb[k * 3 + ch] = row[x][ch].round().clamp(0.0, 255.0) as u8;
                    }
                    mask[k] = 2;
                }
            }
        }
    }
}

fn circ_blur3(v: &[[f32; 3]], r: usize) -> Vec<[f32; 3]> {
    let n = v.len();
    if r == 0 || n == 0 {
        return v.to_vec();
    }
    let r = r.min(n / 2);
    let mut out = vec![[0f32; 3]; n];
    let mut acc = [0f32; 3];
    let cnt = (2 * r + 1) as f32;
    for k in 0..=2 * r {
        let i = (k + n - r) % n;
        for c in 0..3 {
            acc[c] += v[i][c];
        }
    }
    for x in 0..n {
        out[x] = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt];
        let add = (x + r + 1) % n;
        let sub = (x + n - r) % n;
        for c in 0..3 {
            acc[c] += v[add][c] - v[sub][c];
        }
    }
    out
}

/// Riempimento push-pull dei buchi residui (piramide di medie pesate).
pub fn fill_holes(rgb: &mut [u8], mask: &mut [u8], w: usize, h: usize) -> usize {
    let holes = mask.iter().filter(|&&m| m == 0).count();
    if holes == 0 {
        return 0;
    }
    let mut levels: Vec<(Vec<f32>, Vec<f32>, usize, usize)> = Vec::new();
    // livello 0 a metà risoluzione (memoria contenuta anche per panorami 16K)
    let (mut cw, mut ch) = ((w + 1) / 2, (h + 1) / 2);
    let mut c = vec![0f32; cw * ch * 3];
    let mut wt = vec![0f32; cw * ch];
    for y in 0..h {
        for x in 0..w {
            let s = y * w + x;
            if mask[s] == 0 {
                continue;
            }
            let d = (y / 2) * cw + x / 2;
            wt[d] += 1.0;
            for k in 0..3 {
                c[d * 3 + k] += rgb[s * 3 + k] as f32;
            }
        }
    }
    levels.push((c, wt, cw, ch));
    while cw > 1 && ch > 1 {
        let (pc, pw, pcw, pch) = levels.last().unwrap();
        let (nw, nh) = ((pcw + 1) / 2, (pch + 1) / 2);
        let mut nc = vec![0f32; nw * nh * 3];
        let mut nwt = vec![0f32; nw * nh];
        for y in 0..*pch {
            for x in 0..*pcw {
                let s = y * pcw + x;
                let d = (y / 2) * nw + x / 2;
                nwt[d] += pw[s];
                for k in 0..3 {
                    nc[d * 3 + k] += pc[s * 3 + k];
                }
            }
        }
        let all = nwt.iter().all(|&v| v > 0.0);
        cw = nw;
        ch = nh;
        levels.push((nc, nwt, cw, ch));
        if all {
            break;
        }
    }
    // pull: dal livello più grossolano verso quello pieno
    for l in (0..levels.len() - 1).rev() {
        let (coarse, cwt, ccw, _) = {
            let (a, b, cc, d) = &levels[l + 1];
            (a.clone(), b.clone(), *cc, *d)
        };
        let (fc, fw, fcw, fch) = &mut levels[l];
        for y in 0..*fch {
            for x in 0..*fcw {
                let s = y * *fcw + x;
                if fw[s] > 0.0 {
                    continue;
                }
                let d = (y / 2) * ccw + x / 2;
                if cwt[d] > 0.0 {
                    for k in 0..3 {
                        fc[s * 3 + k] = coarse[d * 3 + k] / cwt[d];
                    }
                    fw[s] = 1.0;
                }
            }
        }
        // normalizza i pixel originali del livello per restare medie
        {
            for s in 0..fw.len() {
                if fw[s] > 0.0 && fw[s] != 1.0 {
                    for k in 0..3 {
                        fc[s * 3 + k] /= fw[s];
                    }
                    fw[s] = 1.0;
                }
            }
        }
    }
    let (fc, fw, fcw, _) = &levels[0];
    if levels.len() == 1 {
        // nessun livello più grossolano: normalizza qui
        for y in 0..h {
            for x in 0..w {
                let k = y * w + x;
                let d = (y / 2) * fcw + x / 2;
                if mask[k] == 0 && fw[d] > 0.0 {
                    for c in 0..3 {
                        rgb[k * 3 + c] = (fc[d * 3 + c] / fw[d]).round().clamp(0.0, 255.0) as u8;
                    }
                    mask[k] = 3;
                }
            }
        }
        return holes;
    }
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            if mask[k] == 0 {
                let d = (y / 2) * fcw + x / 2;
                for c in 0..3 {
                    rgb[k * 3 + c] = fc[d * 3 + c].round().clamp(0.0, 255.0) as u8;
                }
                mask[k] = 3;
            }
        }
    }
    holes
}
