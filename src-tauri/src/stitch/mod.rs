//! Motore di assemblaggio Sphere: dagli scatti DJI con orientamento del gimbal
//! a un panorama equirettangolare 360° x 180°.
//!
//! Pipeline: verifica metadati → verifica copertura → decodifica e ridimensionamento →
//! ottimizzazione dell'allineamento (NCC sui dettagli) → compensazione esposizione →
//! fusione pesata → ricostruzione di cielo/nadir → validazione del risultato.
pub mod camera;
pub mod coverage;
pub mod refine;
pub mod render;

use crate::types::*;
use anyhow::Result;
use camera::Camera;
use image::RgbImage;
use rayon::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Focale equivalente 35 mm predefinita (DJI Mini 4 Pro: 24 mm).
pub const DEFAULT_FOCAL35: f64 = 24.0;
/// Soglie di validazione dell'allineamento (NCC dei dettagli nelle sovrapposizioni).
pub const FAIL_MEAN_SCORE: f64 = 0.30;
pub const WARN_IMAGE_SCORE: f64 = 0.20;
const REFINE_DEG_PER_PX: f64 = 0.2;

pub struct StitchOutput {
    pub image: Option<RgbImage>,
    pub report: StitchReport,
}

pub fn focal35_for(m: &ImageMeta, opts: &StitchOptions) -> f64 {
    opts.focal35_override
        .filter(|f| *f > 5.0)
        .or(m.focal_length35.filter(|f| *f > 5.0))
        .unwrap_or(DEFAULT_FOCAL35)
}

pub fn cameras_for(shots: &[ImageMeta], opts: &StitchOptions) -> Vec<Camera> {
    shots
        .iter()
        .filter_map(|m| {
            let g = m.gimbal?;
            Some(Camera::from_ypr(m.width as f64, m.height as f64, focal35_for(m, opts), g.yaw, g.pitch, g.roll))
        })
        .collect()
}

/// Verifica rapida (solo metadati) della completezza del set.
pub fn check_set(shots: &[ImageMeta], opts: &StitchOptions) -> CoverageReport {
    let missing: Vec<String> = shots.iter().filter(|m| m.gimbal.is_none()).map(|m| m.name.clone()).collect();
    let mut rep = coverage::coverage(&cameras_for(shots, opts));
    if !missing.is_empty() {
        rep.complete = false;
    }
    rep.missing_metadata = missing;
    rep
}

pub fn footprints(shots: &[ImageMeta], opts: &StitchOptions) -> Vec<Footprint> {
    shots
        .iter()
        .zip(cameras_for(shots, opts))
        .map(|(m, c)| Footprint { file: m.name.clone(), outline: c.outline(10) })
        .collect()
}

fn failed(report: &mut StitchReport, start: Instant, msg: String) -> StitchOutput {
    report.ok = false;
    report.status = "failed".into();
    report.errors.push(msg);
    report.duration_ms = start.elapsed().as_millis() as u64;
    StitchOutput { image: None, report: report.clone() }
}

pub fn gap_description(g: &Gap) -> String {
    format!("yaw {:.0}°, pitch {:.0}° (~{:.0} gradi²)", g.yaw, g.pitch, g.area_deg2)
}

fn detail_images(smalls: &[(RgbImage, Camera)], scale: f64, radius: usize) -> Vec<refine::RefImg> {
    smalls
        .par_iter()
        .map(|(img, cam)| {
            let c = cam.scaled(scale);
            let im = if scale < 1.0 { crate::imageio::resize(img, c.w as u32, c.h as u32) } else { img.clone() };
            let (w, h) = (im.width() as usize, im.height() as usize);
            let gray: Vec<f32> = im.pixels().map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
            refine::RefImg { detail: refine::detail_from_gray(&gray, w, h, radius), w, h, cam: c }
        })
        .collect()
}

/// Allineamento in due stadi: ricerca esaustiva grossolana (0,5°/px, dettagli ampi) per uscire dai
/// minimi locali, poi discesa fine (0,2°/px). Restituisce le immagini allo stadio fine e i punteggi.
pub fn align(smalls: &[(RgbImage, Camera)], enabled: bool, progress: &dyn Fn(f64), cancel: &AtomicBool) -> Option<(Vec<refine::RefImg>, Vec<Option<f64>>)> {
    let mut fine = detail_images(smalls, 1.0, 3);
    if enabled {
        let mut coarse = detail_images(smalls, REFINE_DEG_PER_PX / 0.5, 2);
        let mut r = refine::Refiner::new(&coarse, 0.5);
        if !r.grid_search(&mut coarse, 3.0, 0.5, 2, &|p| progress(0.4 * p), cancel) {
            return None;
        }
        if !r.optimize(&mut coarse, &[0.5, 0.25], &|p| progress(0.4 + 0.15 * p), cancel) {
            return None;
        }
        for (f, c) in fine.iter_mut().zip(coarse.iter()) {
            f.cam.r = c.cam.r;
        }
        let mut r = refine::Refiner::new(&fine, REFINE_DEG_PER_PX);
        if !r.optimize(&mut fine, &[0.25, 0.12, 0.06], &|p| progress(0.55 + 0.45 * p), cancel) {
            return None;
        }
        let s = r.scores(&fine);
        return Some((fine, s));
    }
    let r = refine::Refiner::new(&fine, REFINE_DEG_PER_PX);
    let s = r.scores(&fine);
    Some((fine, s))
}

/// Assemblaggio completo. `loader` decodifica un file (permette di usare proxy per le anteprime).
pub fn stitch(
    shots: &[ImageMeta],
    opts: &StitchOptions,
    loader: &(dyn Fn(&Path) -> Result<RgbImage> + Sync),
    progress: &(dyn Fn(f64, &str) + Sync),
    cancel: &AtomicBool,
) -> Result<StitchOutput> {
    let start = Instant::now();
    let out_w = (opts.output_width.clamp(512, 16384) / 2 * 2) as usize;
    let out_h = out_w / 2;
    let mut report = StitchReport { images: shots.len() as u32, width: out_w as u32, height: out_h as u32, ..Default::default() };

    // 1. metadati
    progress(0.01, "verifica");
    if shots.len() < 3 {
        return Ok(failed(&mut report, start, "Servono almeno 3 scatti per assemblare un panorama.".into()));
    }
    let cov = check_set(shots, opts);
    report.coverage = cov.clone();
    if !cov.missing_metadata.is_empty() {
        return Ok(failed(
            &mut report,
            start,
            format!(
                "{} scatti non contengono l'orientamento del gimbal DJI (XMP drone-dji), indispensabile per l'assemblaggio: {}",
                cov.missing_metadata.len(),
                cov.missing_metadata.join(", ")
            ),
        ));
    }
    let (w0, h0) = (shots[0].width, shots[0].height);
    if let Some(m) = shots.iter().find(|m| (m.width, m.height) != (w0, h0) && (m.width, m.height) != (h0, w0)) {
        return Ok(failed(&mut report, start, format!("Gli scatti hanno risoluzioni diverse ({} è {}x{}, atteso {}x{}): il set non è omogeneo.", m.name, m.width, m.height, w0, h0)));
    }
    // 2. copertura
    if !cov.complete {
        let list: Vec<String> = cov.gaps.iter().take(4).map(gap_description).collect();
        let msg = format!("Set incompleto: mancano scatti, zone scoperte a {}.", list.join("; "));
        if !opts.force {
            return Ok(failed(&mut report, start, msg + " Ripeti la ripresa o usa \"Assembla comunque\"."));
        }
        report.warnings.push(msg + " Assemblato su richiesta: le zone mancanti sono state ricostruite e il panorama è incompleto.");
    }
    if let Some(s) = cov.sky_fill_from {
        if opts.fill_sky {
            report.warnings.push(format!("Il cielo sopra {:.0}° non è stato fotografato (normale per le riprese Sphere DJI): è stato ricostruito con una sfumatura.", s));
        } else {
            report.warnings.push(format!("Il cielo sopra {:.0}° non è coperto ed è lasciato nero.", s));
        }
    }

    // 3. decodifica (parallela ma limitata per contenere la memoria)
    let cams0 = cameras_for(shots, opts);
    let out_px_per_deg = out_w as f64 / 360.0;
    let ref_px_per_deg = 1.0 / REFINE_DEG_PER_PX;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(rayon::current_num_threads().min(4)).build()?;
    let loaded = std::sync::atomic::AtomicUsize::new(0);
    let decoded: Vec<Result<(RgbImage, RgbImage, Camera, Camera)>> = pool.install(|| {
        shots
            .par_iter()
            .zip(cams0.par_iter())
            .map(|(m, cam)| {
                if cancel.load(Ordering::Relaxed) {
                    anyhow::bail!("annullato");
                }
                let full = loader(Path::new(&m.path))?;
                // la camera è riferita alle dimensioni dichiarate: adegua se il file decodificato (es. proxy) è più piccolo
                let base = cam.scaled(full.width() as f64 / cam.w);
                let src_ppd = base.f * camera::DEG;
                let s_render = (1.15 * out_px_per_deg / src_ppd).min(1.0);
                let s_ref = (1.2 * ref_px_per_deg / src_ppd).min(1.0);
                let rc = base.scaled(s_render);
                let fc = base.scaled(s_ref);
                let render = crate::imageio::resize(&full, rc.w as u32, rc.h as u32);
                let small = crate::imageio::resize(&render, fc.w as u32, fc.h as u32);
                let n = loaded.fetch_add(1, Ordering::Relaxed) + 1;
                progress(0.03 + 0.40 * n as f64 / shots.len() as f64, "decodifica");
                Ok((render, small, rc, fc))
            })
            .collect()
    });
    if cancel.load(Ordering::Relaxed) {
        anyhow::bail!("annullato");
    }
    let mut renders = Vec::new();
    let mut smalls = Vec::new();
    for (m, r) in shots.iter().zip(decoded) {
        match r {
            Ok(v) => {
                renders.push(v);
            }
            Err(e) => return Ok(failed(&mut report, start, format!("Impossibile leggere {}: {e}", m.name))),
        }
    }
    for (_, s, _, fc) in &renders {
        smalls.push((s.clone(), fc.clone()));
    }

    // 4. ottimizzazione dell'allineamento (multi-scala)
    progress(0.45, "allineamento");
    let Some((ref_imgs, scores)) = align(&smalls, opts.refine, &|p| progress(0.45 + 0.25 * p, "allineamento"), cancel) else {
        anyhow::bail!("annullato");
    };
    let adj: Vec<f64> = ref_imgs.iter().zip(smalls.iter()).map(|(r, (_, c0))| r.cam.angle_to(c0)).collect();
    let scored: Vec<f64> = scores.iter().flatten().copied().collect();
    report.alignment = Alignment {
        mean_score: if scored.is_empty() { 0.0 } else { scored.iter().sum::<f64>() / scored.len() as f64 },
        min_score: scored.iter().copied().fold(f64::INFINITY, f64::min).min(1.0).max(-1.0),
        scored_images: scored.len() as u32,
        max_adjust_deg: adj.iter().copied().fold(0.0, f64::max),
        mean_adjust_deg: adj.iter().sum::<f64>() / adj.len().max(1) as f64,
    };
    if scored.is_empty() {
        report.alignment.min_score = 0.0;
    }

    // 5. compensazione esposizione
    progress(0.71, "esposizione");
    let gains = if opts.exposure_compensation {
        let inp: Vec<(&[u8], usize, usize, Camera)> = smalls
            .iter()
            .zip(ref_imgs.iter())
            .map(|((img, _), r)| (img.as_raw().as_slice(), img.width() as usize, img.height() as usize, r.cam.clone()))
            .collect();
        render::compute_gains(&inp)
    } else {
        vec![[1.0; 3]; shots.len()]
    };

    // 6. fusione a piena risoluzione: le correzioni trovate a bassa risoluzione valgono anche qui
    let rimgs: Vec<render::RenderImg> = renders
        .iter()
        .zip(ref_imgs.iter())
        .zip(gains.iter())
        .map(|(((img, _, rc, _), r), g)| render::RenderImg {
            rgb: img.as_raw(),
            w: img.width() as usize,
            h: img.height() as usize,
            cam: Camera { r: r.cam.r, ..rc.clone() },
            gain: *g,
        })
        .collect();
    progress(0.74, "fusione");
    let Some((mut rgb, mut mask)) = render::blend(&rimgs, out_w, opts.blend_sharpness, &|p| progress(0.74 + 0.18 * p, "fusione"), cancel) else {
        anyhow::bail!("annullato");
    };

    // 7. ricostruzione zone scoperte
    progress(0.93, "ricostruzione");
    if opts.fill_sky {
        render::fill_poles(&mut rgb, &mut mask, out_w, out_h);
        let holes = render::fill_holes(&mut rgb, &mut mask, out_w, out_h);
        if holes > 0 && cov.complete {
            report.warnings.push(format!("Ricostruiti {} pixel non coperti da nessuno scatto (piccole lacune).", holes));
        }
    }

    // 8. validazione
    report.poses = shots
        .iter()
        .zip(ref_imgs.iter())
        .zip(scores.iter())
        .zip(gains.iter())
        .map(|(((m, r), s), g)| {
            let (yaw, pitch, roll) = r.cam.ypr();
            PoseOut { file: m.name.clone(), yaw, pitch, roll, score: *s, gain: [g[0] as f64, g[1] as f64, g[2] as f64] }
        })
        .collect();
    let a = report.alignment.clone();
    if a.scored_images == 0 {
        report.warnings.push("Le zone di sovrapposizione hanno pochi dettagli (cielo, acqua): non è stato possibile verificare l'allineamento, controlla il risultato.".into());
    } else if a.mean_score < FAIL_MEAN_SCORE {
        return Ok(failed(
            &mut report,
            start,
            format!(
                "Allineamento non riuscito: le sovrapposizioni tra gli scatti non corrispondono (punteggio medio {:.2}, minimo richiesto {:.2}). Gli scatti potrebbero non appartenere allo stesso panorama o i metadati del gimbal non sono affidabili.",
                a.mean_score, FAIL_MEAN_SCORE
            ),
        ));
    } else {
        let bad: Vec<String> = report.poses.iter().filter(|p| p.score.map(|s| s < WARN_IMAGE_SCORE).unwrap_or(false)).map(|p| p.file.clone()).collect();
        if !bad.is_empty() {
            report.warnings.push(format!("Allineamento incerto per: {} (possibili giunzioni visibili).", bad.join(", ")));
        }
    }
    if a.max_adjust_deg > 4.0 {
        report.warnings.push(format!("Alcuni scatti sono stati corretti di {:.1}° rispetto ai dati del gimbal: verifica le giunzioni.", a.max_adjust_deg));
    }
    report.ok = true;
    report.status = if report.warnings.is_empty() { "success".into() } else { "warning".into() };
    report.duration_ms = start.elapsed().as_millis() as u64;
    progress(1.0, "completato");
    Ok(StitchOutput { image: RgbImage::from_raw(out_w as u32, out_h as u32, rgb), report })
}
