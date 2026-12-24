//! Verifica della completezza di un set Sphere: quali zone della sfera sono coperte dagli scatti.
use super::camera::{dir, Camera};
use crate::types::{CoverageReport, Gap};

/// Sotto questa elevazione la sfera deve essere coperta dagli scatti (fino al nadir).
pub const REQUIRED_TOP_LAT: f64 = 15.0;
/// Sotto questa latitudine i piccoli buchi al nadir vengono ricostruiti.
pub const NADIR_LAT: f64 = -75.0;
/// Buchi più piccoli di quest'area (gradi quadrati) vengono riempiti, oltre sono lacune.
pub const SMALL_HOLE_DEG2: f64 = 4.0;

pub fn coverage(cams: &[Camera]) -> CoverageReport {
    let (w, h) = (720usize, 360usize);
    let step = 0.5;
    let mut covered = vec![false; w * h];
    for j in 0..h {
        let lat = 90.0 - (j as f64 + 0.5) * step;
        for i in 0..w {
            let lon = (i as f64 + 0.5) * step - 180.0;
            let d = dir(lon, lat);
            covered[j * w + i] = cams.iter().any(|c| c.project(&d).map(|(x, y)| c.inside(x, y, 1.0)).unwrap_or(false));
        }
    }
    analyze(&covered, w, h)
}

pub fn analyze(covered: &[bool], w: usize, h: usize) -> CoverageReport {
    let step = 180.0 / h as f64;
    let lat_of = |j: usize| 90.0 - (j as f64 + 0.5) * step;
    let cell_area = |j: usize| (lat_of(j).to_radians().cos()) * step * step;
    let mut total = 0.0;
    let mut cov = 0.0;
    let mut sky_from: Option<f64> = None;
    let mut nadir = false;
    for j in 0..h {
        let a = cell_area(j);
        for i in 0..w {
            total += a;
            if covered[j * w + i] {
                cov += a;
            } else {
                let lat = lat_of(j);
                if lat > REQUIRED_TOP_LAT {
                    sky_from = Some(sky_from.map_or(lat, |s: f64| s.min(lat)));
                } else if lat < NADIR_LAT {
                    nadir = true;
                }
            }
        }
    }
    // componenti connesse di pixel scoperti nella fascia obbligatoria (con avvolgimento in longitudine)
    let in_band = |j: usize| {
        let l = lat_of(j);
        l <= REQUIRED_TOP_LAT && l >= NADIR_LAT
    };
    let mut seen = vec![false; w * h];
    let mut gaps = Vec::new();
    let mut small = 0u32;
    for j0 in 0..h {
        if !in_band(j0) {
            continue;
        }
        for i0 in 0..w {
            let k0 = j0 * w + i0;
            if covered[k0] || seen[k0] {
                continue;
            }
            let mut stack = vec![(i0, j0)];
            seen[k0] = true;
            let (mut area, mut sx, mut sy, mut sl) = (0.0, 0.0, 0.0, 0.0);
            while let Some((i, j)) = stack.pop() {
                let a = cell_area(j);
                area += a;
                let lon = ((i as f64 + 0.5) * step - 180.0).to_radians();
                sx += lon.sin() * a;
                sy += lon.cos() * a;
                sl += lat_of(j) * a;
                let nb = [((i + w - 1) % w, j), ((i + 1) % w, j), (i, j.wrapping_sub(1)), (i, j + 1)];
                for (ni, nj) in nb {
                    if nj >= h || !in_band(nj) {
                        continue;
                    }
                    let k = nj * w + ni;
                    if !covered[k] && !seen[k] {
                        seen[k] = true;
                        stack.push((ni, nj));
                    }
                }
            }
            if area >= SMALL_HOLE_DEG2 {
                gaps.push(Gap { yaw: sx.atan2(sy).to_degrees(), pitch: sl / area, area_deg2: area });
            } else {
                small += 1;
            }
        }
    }
    gaps.sort_by(|a, b| b.area_deg2.partial_cmp(&a.area_deg2).unwrap());
    CoverageReport {
        covered: cov / total,
        complete: gaps.is_empty(),
        gaps,
        small_holes: small,
        sky_fill_from: sky_from,
        nadir_fill: nadir,
        missing_metadata: vec![],
    }
}
