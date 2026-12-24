//! Modello di camera rettilinea orientata (yaw/pitch/roll del gimbal) e geometria della sfera.
//!
//! Sistema di riferimento del mondo: x = est, y = alto, z = nord.
//! Equirettangolare: longitudine -180..180 (0 = nord al centro), latitudine +90 (zenit) .. -90 (nadir).

pub type V3 = [f64; 3];
pub const DIAG_35MM: f64 = 43.2666;
pub const DEG: f64 = std::f64::consts::PI / 180.0;

#[inline]
pub fn dot(a: &V3, b: &V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: &V3, b: &V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn norm(a: V3) -> V3 {
    let l = dot(&a, &a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Direzione dal punto equirettangolare (gradi).
#[inline]
pub fn dir(lon: f64, lat: f64) -> V3 {
    let (sl, cl) = (lat * DEG).sin_cos();
    let (so, co) = (lon * DEG).sin_cos();
    [cl * so, sl, cl * co]
}
/// (lon, lat) in gradi da una direzione.
#[inline]
pub fn lonlat(d: &V3) -> (f64, f64) {
    (d[0].atan2(d[2]) / DEG, d[1].clamp(-1.0, 1.0).asin() / DEG)
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub w: f64,
    pub h: f64,
    pub f: f64,
    pub cx: f64,
    pub cy: f64,
    /// righe: destra, alto, avanti (in coordinate mondo)
    pub r: [V3; 3],
}

impl Camera {
    pub fn focal_px(w: f64, h: f64, focal35: f64) -> f64 {
        focal35 / DIAG_35MM * (w * w + h * h).sqrt()
    }

    pub fn from_ypr(w: f64, h: f64, focal35: f64, yaw: f64, pitch: f64, roll: f64) -> Camera {
        let (sy, cy) = (yaw * DEG).sin_cos();
        let (sp, cp) = (pitch * DEG).sin_cos();
        let (sr, cr) = (roll * DEG).sin_cos();
        let fwd = [cp * sy, sp, cp * cy];
        let right0 = [cy, 0.0, -sy];
        let up0 = cross(&fwd, &right0);
        let right = [right0[0] * cr - up0[0] * sr, right0[1] * cr - up0[1] * sr, right0[2] * cr - up0[2] * sr];
        let up = [up0[0] * cr + right0[0] * sr, up0[1] * cr + right0[1] * sr, up0[2] * cr + right0[2] * sr];
        Camera { w, h, f: Self::focal_px(w, h, focal35), cx: (w - 1.0) / 2.0, cy: (h - 1.0) / 2.0, r: [right, up, fwd] }
    }

    /// Stessa camera per un'immagine ridimensionata di un fattore `s`.
    pub fn scaled(&self, s: f64) -> Camera {
        let w = (self.w * s).round().max(1.0);
        let h = (self.h * s).round().max(1.0);
        let sx = w / self.w;
        Camera { w, h, f: self.f * sx, cx: (w - 1.0) / 2.0, cy: (h - 1.0) / 2.0, r: self.r }
    }

    /// Piccola rotazione espressa negli assi della camera (pan attorno all'asse alto,
    /// tilt attorno all'asse destro, roll attorno all'asse ottico). Non degenera per gli scatti al nadir.
    pub fn rotated(&self, pan: f64, tilt: f64, roll: f64) -> Camera {
        let (sa, ca) = (pan * DEG).sin_cos();
        let (sb, cb) = (tilt * DEG).sin_cos();
        let (sc, cc) = (roll * DEG).sin_cos();
        let ry = [[ca, 0.0, -sa], [0.0, 1.0, 0.0], [sa, 0.0, ca]];
        let rx = [[1.0, 0.0, 0.0], [0.0, cb, sb], [0.0, -sb, cb]];
        let rz = [[cc, -sc, 0.0], [sc, cc, 0.0], [0.0, 0.0, 1.0]];
        let a = matmul(&rz, &matmul(&rx, &ry));
        let mut r = [[0.0; 3]; 3];
        for k in 0..3 {
            for j in 0..3 {
                for c in 0..3 {
                    r[k][c] += a[k][j] * self.r[j][c];
                }
            }
        }
        // ri-ortonormalizza per evitare deriva numerica
        let fwd = norm(r[2]);
        let right = norm(cross(&r[1], &fwd));
        let up = cross(&fwd, &right);
        Camera { r: [right, up, fwd], ..self.clone() }
    }

    /// Angolo (gradi) tra gli orientamenti di due camere.
    pub fn angle_to(&self, o: &Camera) -> f64 {
        // traccia di R1 * R2^T
        let mut tr = 0.0;
        for k in 0..3 {
            tr += dot(&self.r[k], &o.r[k]);
        }
        (((tr - 1.0) / 2.0).clamp(-1.0, 1.0)).acos() / DEG
    }

    pub fn ypr(&self) -> (f64, f64, f64) {
        let f = self.r[2];
        let pitch = f[1].clamp(-1.0, 1.0).asin() / DEG;
        let yaw = f[0].atan2(f[2]) / DEG;
        let (sy, cy) = (yaw * DEG).sin_cos();
        let right0 = [cy, 0.0, -sy];
        let up0 = cross(&f, &right0);
        let roll = (-dot(&self.r[0], &up0)).atan2(dot(&self.r[0], &right0)) / DEG;
        (yaw, pitch, roll)
    }

    /// Proietta una direzione del mondo nei pixel dell'immagine (None se dietro la camera).
    #[inline]
    pub fn project(&self, d: &V3) -> Option<(f64, f64)> {
        let zc = dot(&self.r[2], d);
        if zc < 1e-4 {
            return None;
        }
        let inv = self.f / zc;
        Some((self.cx + dot(&self.r[0], d) * inv, self.cy - dot(&self.r[1], d) * inv))
    }

    #[inline]
    pub fn inside(&self, px: f64, py: f64, margin: f64) -> bool {
        px >= margin && py >= margin && px <= self.w - 1.0 - margin && py <= self.h - 1.0 - margin
    }

    /// Peso di fusione: 1 al centro, 0 sui bordi.
    #[inline]
    pub fn weight(&self, px: f64, py: f64) -> f64 {
        let nx = 1.0 - ((px - self.cx) / (self.w * 0.5)).abs();
        let ny = 1.0 - ((py - self.cy) / (self.h * 0.5)).abs();
        if nx <= 0.0 || ny <= 0.0 { 0.0 } else { nx * ny }
    }

    pub fn ray(&self, px: f64, py: f64) -> V3 {
        let x = (px - self.cx) / self.f;
        let y = -(py - self.cy) / self.f;
        norm([
            self.r[0][0] * x + self.r[1][0] * y + self.r[2][0],
            self.r[0][1] * x + self.r[1][1] * y + self.r[2][1],
            self.r[0][2] * x + self.r[1][2] * y + self.r[2][2],
        ])
    }

    /// Contorno dell'immagine sulla sfera (lon, lat) con `n` punti per lato.
    pub fn outline(&self, n: usize) -> Vec<(f64, f64)> {
        let (w, h) = (self.w - 1.0, self.h - 1.0);
        let mut pts = Vec::with_capacity(4 * n);
        for i in 0..n {
            pts.push(lonlat(&self.ray(w * i as f64 / n as f64, 0.0)));
        }
        for i in 0..n {
            pts.push(lonlat(&self.ray(w, h * i as f64 / n as f64)));
        }
        for i in 0..n {
            pts.push(lonlat(&self.ray(w - w * i as f64 / n as f64, h)));
        }
        for i in 0..n {
            pts.push(lonlat(&self.ray(0.0, h - h * i as f64 / n as f64)));
        }
        pts
    }

    /// Area occupata sull'equirettangolare: (lat_min, lat_max, lon_centro, semiampiezza_lon) in gradi.
    pub fn bounds(&self, margin_deg: f64) -> Bounds {
        let center = lonlat(&self.r[2]).0;
        let mut lat_min: f64 = 90.0;
        let mut lat_max: f64 = -90.0;
        let mut half: f64 = 0.0;
        for (lon, lat) in self.outline(24) {
            lat_min = lat_min.min(lat);
            lat_max = lat_max.max(lat);
            let d = (lon - center + 540.0).rem_euclid(360.0) - 180.0;
            half = half.max(d.abs());
        }
        let mut full = false;
        for (pole, lat) in [([0.0, 1.0, 0.0], 90.0), ([0.0, -1.0, 0.0], -90.0)] {
            if let Some((px, py)) = self.project(&pole) {
                if self.inside(px, py, 0.0) {
                    full = true;
                    if lat > 0.0 { lat_max = 90.0 } else { lat_min = -90.0 }
                }
            }
        }
        // vicino ai poli i meridiani convergono: allarga l'intervallo di longitudine
        if lat_max > 80.0 || lat_min < -80.0 {
            half = half.max(120.0);
        }
        Bounds {
            lat_min: (lat_min - margin_deg).max(-90.0),
            lat_max: (lat_max + margin_deg).min(90.0),
            lon_center: center,
            lon_half: if full { 180.0 } else { (half + margin_deg).min(180.0) },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub lat_min: f64,
    pub lat_max: f64,
    pub lon_center: f64,
    pub lon_half: f64,
}

impl Bounds {
    /// Intervalli di righe e colonne (con avvolgimento) su una griglia W x H.
    pub fn grid_range(&self, w: usize, h: usize) -> (usize, usize, isize, usize) {
        let row0 = (((90.0 - self.lat_max) / 180.0 * h as f64).floor().max(0.0)) as usize;
        let row1 = (((90.0 - self.lat_min) / 180.0 * h as f64).ceil() as usize).min(h);
        if self.lon_half >= 180.0 {
            return (row0, row1, 0, w);
        }
        let c0 = ((self.lon_center - self.lon_half + 180.0) / 360.0 * w as f64).floor() as isize;
        let c1 = ((self.lon_center + self.lon_half + 180.0) / 360.0 * w as f64).ceil() as isize;
        (row0, row1, c0, ((c1 - c0) as usize).min(w))
    }
}

fn matmul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_projects_to_center() {
        for &(y, p, r) in &[(0.0, 0.0, 0.0), (45.0, -30.0, 2.0), (200.0, -90.0, 0.0), (-10.0, 20.0, -3.0)] {
            let c = Camera::from_ypr(4000.0, 3000.0, 24.0, y, p, r);
            let (px, py) = c.project(&dir(y, p)).unwrap();
            assert!((px - c.cx).abs() < 1e-6 && (py - c.cy).abs() < 1e-6);
            let (yy, pp, rr) = c.ypr();
            if p > -89.0 {
                assert!(((yy - y + 540.0).rem_euclid(360.0) - 180.0).abs() < 1e-6, "{yy} {y}");
                assert!((pp - p).abs() < 1e-6 && (rr - r).abs() < 1e-6, "{pp} {rr}");
            }
        }
    }
    #[test]
    fn up_is_up() {
        let c = Camera::from_ypr(4000.0, 3000.0, 24.0, 30.0, 0.0, 0.0);
        let (_, py) = c.project(&dir(30.0, 10.0)).unwrap();
        assert!(py < c.cy);
        let (px, _) = c.project(&dir(40.0, 0.0)).unwrap();
        assert!(px > c.cx);
    }
    #[test]
    fn rotation_small() {
        let c = Camera::from_ypr(4000.0, 3000.0, 24.0, 0.0, -90.0, 0.0);
        let r = c.rotated(1.0, 0.5, 0.2);
        let a = c.angle_to(&r);
        assert!(a > 1.0 && a < 1.3, "{a}");
    }
}
