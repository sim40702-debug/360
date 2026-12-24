//! Ottimizzazione dell'allineamento: corregge gli orientamenti del gimbal (precisi a ~1-2°)
//! massimizzando la correlazione normalizzata (NCC) dei dettagli nelle zone di sovrapposizione.
use super::camera::{dir, Camera};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct RefImg {
    /// luminanza filtrata passa-alto (dettagli), indipendente dall'esposizione
    pub detail: Vec<f32>,
    pub w: usize,
    pub h: usize,
    pub cam: Camera,
}

#[derive(Clone, Copy)]
struct Region {
    row0: usize,
    row1: usize,
    c0: isize,
    nc: usize,
}

#[derive(Default, Clone, Copy)]
struct Stats {
    n: f64,
    s: f64,
    o: f64,
    ss: f64,
    oo: f64,
    so: f64,
}
impl Stats {
    fn add(mut self, b: Stats) -> Stats {
        self.n += b.n;
        self.s += b.s;
        self.o += b.o;
        self.ss += b.ss;
        self.oo += b.oo;
        self.so += b.so;
        self
    }
    fn ncc(&self) -> Option<(f64, f64, f64)> {
        if self.n < 200.0 {
            return None;
        }
        let ms = self.s / self.n;
        let mo = self.o / self.n;
        let vs = (self.ss / self.n - ms * ms).max(0.0);
        let vo = (self.oo / self.n - mo * mo).max(0.0);
        if vs < 1e-6 || vo < 1e-6 {
            return None;
        }
        let cov = self.so / self.n - ms * mo;
        Some((cov / (vs * vo).sqrt(), vs.sqrt(), vo.sqrt()))
    }
}

/// Filtro passa-alto: luminanza meno la sua sfocatura (box blur ripetuto).
pub fn detail_from_gray(g: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut b = g.to_vec();
    for _ in 0..2 {
        b = box_blur(&b, w, h, radius);
    }
    g.iter().zip(b.iter()).map(|(a, c)| (a - c).clamp(-60.0, 60.0)).collect()
}

pub fn box_blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0f32; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let s = &src[y * w..(y + 1) * w];
        let mut acc = 0f32;
        let mut cnt = 0f32;
        for x in 0..r.min(w) {
            acc += s[x];
            cnt += 1.0;
        }
        for x in 0..w {
            if x + r < w {
                acc += s[x + r];
                cnt += 1.0;
            }
            if x > r {
                acc -= s[x - r - 1];
                cnt -= 1.0;
            }
            row[x] = acc / cnt;
        }
    });
    let mut out = vec![0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(h);
        let inv = 1.0 / (y1 - y0) as f32;
        for yy in y0..y1 {
            let t = &tmp[yy * w..(yy + 1) * w];
            for x in 0..w {
                row[x] += t[x];
            }
        }
        for v in row.iter_mut() {
            *v *= inv;
        }
    });
    out
}

#[inline]
pub fn sample_f32(img: &[f32], w: usize, x: f64, y: f64) -> f32 {
    let x0 = x as usize;
    let y0 = y as usize;
    let fx = (x - x0 as f64) as f32;
    let fy = (y - y0 as f64) as f32;
    let i = y0 * w + x0;
    let a = img[i] + (img[i + 1] - img[i]) * fx;
    let b = img[i + w] + (img[i + w + 1] - img[i + w]) * fx;
    a + (b - a) * fy
}

pub struct Refiner {
    gw: usize,
    gh: usize,
    dirs: Vec<[f64; 3]>,
    regions: Vec<Region>,
    own_v: Vec<Vec<f32>>,
    own_w: Vec<Vec<f32>>,
    sum_v: Vec<f32>,
    sum_w: Vec<f32>,
    init: Vec<Camera>,
    pub lambda: f64,
}

impl Refiner {
    pub fn new(imgs: &[RefImg], deg_per_px: f64) -> Refiner {
        let gw = (360.0 / deg_per_px).round() as usize;
        let gh = gw / 2;
        let mut dirs = Vec::with_capacity(gw * gh);
        for j in 0..gh {
            let lat = 90.0 - (j as f64 + 0.5) * 180.0 / gh as f64;
            for i in 0..gw {
                dirs.push(dir((i as f64 + 0.5) * 360.0 / gw as f64 - 180.0, lat));
            }
        }
        let regions: Vec<Region> = imgs
            .iter()
            .map(|im| {
                let (row0, row1, c0, nc) = im.cam.bounds(6.0).grid_range(gw, gh);
                Region { row0, row1, c0, nc }
            })
            .collect();
        let mut r = Refiner {
            gw,
            gh,
            dirs,
            own_v: regions.iter().map(|g| vec![0.0; (g.row1 - g.row0) * g.nc]).collect(),
            own_w: regions.iter().map(|g| vec![0.0; (g.row1 - g.row0) * g.nc]).collect(),
            regions,
            sum_v: vec![0.0; gw * gh],
            sum_w: vec![0.0; gw * gh],
            init: imgs.iter().map(|i| i.cam.clone()).collect(),
            lambda: 0.004,
        };
        for k in 0..imgs.len() {
            r.set_projection(k, &imgs[k], &imgs[k].cam.clone());
        }
        r
    }

    fn project(&self, k: usize, im: &RefImg, cam: &Camera) -> (Vec<f32>, Vec<f32>) {
        let g = self.regions[k];
        let n = (g.row1 - g.row0) * g.nc;
        let mut v = vec![0f32; n];
        let mut wt = vec![0f32; n];
        v.par_chunks_mut(g.nc).zip(wt.par_chunks_mut(g.nc)).enumerate().for_each(|(rj, (vr, wr))| {
            let j = g.row0 + rj;
            for q in 0..g.nc {
                let col = (g.c0 + q as isize).rem_euclid(self.gw as isize) as usize;
                let d = &self.dirs[j * self.gw + col];
                if let Some((px, py)) = cam.project(d) {
                    if cam.inside(px, py, 1.0) {
                        let w = cam.weight(px, py) as f32;
                        if w > 0.02 {
                            vr[q] = sample_f32(&im.detail, im.w, px, py) * w;
                            wr[q] = w;
                        }
                    }
                }
            }
        });
        (v, wt)
    }

    fn apply(&mut self, k: usize, sign: f32) {
        let g = self.regions[k];
        for rj in 0..(g.row1 - g.row0) {
            let j = g.row0 + rj;
            for q in 0..g.nc {
                let col = (g.c0 + q as isize).rem_euclid(self.gw as isize) as usize;
                let gi = j * self.gw + col;
                let li = rj * g.nc + q;
                self.sum_v[gi] += sign * self.own_v[k][li];
                self.sum_w[gi] += sign * self.own_w[k][li];
            }
        }
    }

    fn set_projection(&mut self, k: usize, im: &RefImg, cam: &Camera) {
        self.apply(k, -1.0);
        let (v, w) = self.project(k, im, cam);
        self.own_v[k] = v;
        self.own_w[k] = w;
        self.apply(k, 1.0);
    }

    fn stats(&self, k: usize, im: &RefImg, cam: &Camera) -> Stats {
        let g = self.regions[k];
        (0..(g.row1 - g.row0))
            .into_par_iter()
            .map(|rj| {
                let j = g.row0 + rj;
                let mut st = Stats::default();
                for q in 0..g.nc {
                    let col = (g.c0 + q as isize).rem_euclid(self.gw as isize) as usize;
                    let gi = j * self.gw + col;
                    let li = rj * g.nc + q;
                    let ow = self.sum_w[gi] - self.own_w[k][li];
                    if ow < 0.05 {
                        continue;
                    }
                    let d = &self.dirs[gi];
                    if let Some((px, py)) = cam.project(d) {
                        if cam.inside(px, py, 1.0) && cam.weight(px, py) > 0.03 {
                            let s = sample_f32(&im.detail, im.w, px, py) as f64;
                            let o = ((self.sum_v[gi] - self.own_v[k][li]) / ow) as f64;
                            st.n += 1.0;
                            st.s += s;
                            st.o += o;
                            st.ss += s * s;
                            st.oo += o * o;
                            st.so += s * o;
                        }
                    }
                }
                st
            })
            .reduce(Stats::default, Stats::add)
    }

    fn cost(&self, k: usize, im: &RefImg, cam: &Camera) -> f64 {
        let a = cam.angle_to(&self.init[k]);
        let reg = self.lambda * a * a;
        match self.stats(k, im, cam).ncc() {
            Some((ncc, _, _)) => -ncc + reg,
            None => reg,
        }
    }

    /// Ricerca esaustiva di pan/tilt in ±range (gradi) con passo `step`, per ciascuna immagine.
    pub fn grid_search(&mut self, imgs: &mut [RefImg], range: f64, step: f64, passes: usize, progress: &dyn Fn(f64), cancel: &AtomicBool) -> bool {
        let n = (range / step).round() as i32;
        let total = (passes * imgs.len()) as f64;
        let mut done = 0.0;
        for _ in 0..passes {
            for k in 0..imgs.len() {
                if cancel.load(Ordering::Relaxed) {
                    return false;
                }
                let base = imgs[k].cam.clone();
                let mut best = self.cost(k, &imgs[k], &base);
                let mut best_cam = base.clone();
                for a in -n..=n {
                    for b in -n..=n {
                        if a == 0 && b == 0 {
                            continue;
                        }
                        let cand = base.rotated(a as f64 * step, b as f64 * step, 0.0);
                        let c = self.cost(k, &imgs[k], &cand);
                        if c < best - 1e-5 {
                            best = c;
                            best_cam = cand;
                        }
                    }
                }
                if best_cam.angle_to(&base) > 1e-9 {
                    imgs[k].cam = best_cam.clone();
                    let im = &imgs[k];
                    self.set_projection(k, im, &best_cam);
                }
                done += 1.0;
                progress(done / total);
            }
        }
        true
    }

    /// Discesa per coordinate a passi decrescenti. Restituisce false se annullato.
    pub fn optimize(&mut self, imgs: &mut [RefImg], steps: &[f64], progress: &dyn Fn(f64), cancel: &AtomicBool) -> bool {
        let passes = 2;
        let total = (steps.len() * passes * imgs.len()) as f64;
        let mut done = 0.0;
        for &step in steps {
            for _ in 0..passes {
                for k in 0..imgs.len() {
                    if cancel.load(Ordering::Relaxed) {
                        return false;
                    }
                    let mut cur = imgs[k].cam.clone();
                    let mut best = self.cost(k, &imgs[k], &cur);
                    let mut moved = false;
                    for axis in 0..3 {
                        for sgn in [1.0, -1.0] {
                            let mut d = [0.0; 3];
                            d[axis] = step * sgn;
                            let cand = cur.rotated(d[0], d[1], d[2]);
                            let c = self.cost(k, &imgs[k], &cand);
                            if c < best - 1e-5 {
                                best = c;
                                cur = cand;
                                moved = true;
                                break;
                            }
                        }
                    }
                    if moved {
                        imgs[k].cam = cur.clone();
                        let im = &imgs[k];
                        self.set_projection(k, im, &cur);
                    }
                    done += 1.0;
                    progress(done / total);
                }
            }
        }
        true
    }

    /// Punteggio finale per immagine: Some(ncc) solo se la sovrapposizione ha abbastanza dettaglio.
    pub fn scores(&self, imgs: &[RefImg]) -> Vec<Option<f64>> {
        (0..imgs.len())
            .map(|k| {
                let st = self.stats(k, &imgs[k], &imgs[k].cam);
                match st.ncc() {
                    Some((ncc, ss, so)) if st.n > 300.0 && ss > 1.2 && so > 1.0 => Some(ncc),
                    _ => None,
                }
            })
            .collect()
    }

    pub fn grid_size(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }
}
