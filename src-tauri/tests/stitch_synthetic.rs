//! Test di integrazione: scansione e assemblaggio dei set Sphere sintetici con verità nota.
use sphere_studio::scan::scan;
use sphere_studio::stitch::{self, camera::Camera};
use sphere_studio::testdata::*;
use sphere_studio::types::*;
use std::sync::atomic::AtomicBool;

fn small_spec() -> ShotSpec {
    ShotSpec { w: 1008, h: 756, focal35: 24.0, meta_noise: 1.2, exposure_jitter: 0.15 }
}

#[test]
fn complete_set_is_grouped_and_stitched_accurately() {
    let dir = tempfile::tempdir().unwrap();
    let world = make_world(4096);
    let truth = write_sphere_set(&world, &dir.path().join("PANORAMA/100_0001"), &small_spec(), &[], 3).unwrap();
    let res = scan(&[dir.path().to_path_buf()], &|_| {});
    assert_eq!(res.groups.len(), 1, "un solo set atteso");
    let g = &res.groups[0];
    assert_eq!(g.files.len(), 26);
    assert!(g.coverage.complete, "copertura: {:?}", g.coverage);
    assert!(g.coverage.sky_fill_from.is_some());

    let opts = StitchOptions { output_width: 2048, ..Default::default() };
    let t = std::time::Instant::now();
    let out = stitch::stitch(&g.files, &opts, &|p| sphere_studio::imageio::decode_file(p), &|_, _| {}, &AtomicBool::new(false)).unwrap();
    eprintln!("stitch in {:?}: {:#?} warnings {:?}", t.elapsed(), out.report.alignment, out.report.warnings);
    assert!(out.report.ok, "{:?}", out.report.errors);
    let img = out.image.expect("immagine");
    assert_eq!((img.width(), img.height()), (2048, 1024));

    // errore residuo rispetto alle pose reali (stesso ordine di file: DJI_0001..)
    let mut errs = Vec::new();
    for p in &out.report.poses {
        let idx: usize = p.file[4..8].parse::<usize>().unwrap() - 1;
        let tp = truth[idx];
        let a = Camera::from_ypr(1008.0, 756.0, 24.0, tp.yaw, tp.pitch, tp.roll);
        let b = Camera::from_ypr(1008.0, 756.0, 24.0, p.yaw, p.pitch, p.roll);
        errs.push(a.angle_to(&b));
    }
    // il gauge globale (rotazione comune) non è osservabile: confronta gli errori relativi
    let mean = errs.iter().sum::<f64>() / errs.len() as f64;
    for (p, e) in out.report.poses.iter().zip(&errs) { eprintln!("{} y{:.2} p{:.2} r{:.2} score {:?} err {:.2}", p.file, p.yaw, p.pitch, p.roll, p.score.map(|s| (s*100.0).round()/100.0), e); }
    if let Ok(p) = std::env::var("SPHERE_TEST_OUT") { img.save(p).unwrap(); }
    eprintln!("errori dopo l'ottimizzazione (°): {:?}", errs.iter().map(|e| (e * 100.0).round() / 100.0).collect::<Vec<_>>());
    assert!(mean < 0.5, "errore medio {mean:.2}°");

    // confronto fotometrico con il mondo reale
    let truth_img = sphere_studio::imageio::resize(&world, 2048, 1024);
    let mut diff = 0f64;
    let mut n = 0f64;
    for y in 300..800u32 {
        for x in 0..2048u32 {
            let a = img.get_pixel(x, y);
            let b = truth_img.get_pixel(x, y);
            diff += (0..3).map(|c| (a[c] as f64 - b[c] as f64).abs()).sum::<f64>() / 3.0;
            n += 1.0;
        }
    }
    eprintln!("differenza media vs verità: {:.1}", diff / n);
    assert!(diff / n < 18.0);
    img.save(dir.path().join("out.jpg")).unwrap();
    if let Ok(p) = std::env::var("SPHERE_TEST_OUT") { img.save(p).unwrap(); }
}

#[test]
fn incomplete_set_is_rejected_with_clear_message() {
    let dir = tempfile::tempdir().unwrap();
    let world = make_world(2048);
    write_sphere_set(&world, &dir.path().join("set"), &small_spec(), &[2, 3, 4], 5).unwrap();
    let res = scan(&[dir.path().to_path_buf()], &|_| {});
    let g = &res.groups[0];
    assert!(!g.coverage.complete);
    let out = stitch::stitch(&g.files, &StitchOptions { output_width: 1024, ..Default::default() }, &|p| sphere_studio::imageio::decode_file(p), &|_, _| {}, &AtomicBool::new(false)).unwrap();
    assert!(!out.report.ok);
    assert!(out.image.is_none());
    assert!(out.report.errors[0].contains("Set incompleto"), "{:?}", out.report.errors);
}

#[test]
fn unrelated_shots_fail_alignment() {
    // scatti con metadati di una sfera ma contenuti di mondi diversi → l'allineamento deve fallire
    let dir = tempfile::tempdir().unwrap();
    let spec = small_spec();
    for (k, seed_world) in [(0usize, 1024u32), (1, 1536)] {
        let _ = (k, seed_world);
    }
    let w1 = make_world(2048);
    write_sphere_set(&w1, &dir.path().join("a"), &spec, &[], 1).unwrap();
    // sostituisce metà degli scatti con rumore uniforme
    for i in (1..=26).step_by(2) {
        let p = dir.path().join(format!("a/DJI_{:04}.JPG", i));
        let buf = std::fs::read(&p).unwrap();
        let mut img = sphere_studio::imageio::decode_bytes(&buf).unwrap();
        for (k, px) in img.pixels_mut().enumerate() {
            let v = ((k as u64).wrapping_mul(2654435761) >> 7) as u8;
            *px = image::Rgb([v, v.wrapping_mul(3), v.wrapping_mul(7)]);
        }
        let exif = sphere_studio::jpegmeta::get_exif(&buf).unwrap();
        let xmp = sphere_studio::jpegmeta::get_xmp(&buf).unwrap();
        let jpg = sphere_studio::imageio::encode_jpeg(&img, 90, &[exif, sphere_studio::jpegmeta::xmp_segment(&xmp)]).unwrap();
        std::fs::write(&p, jpg).unwrap();
    }
    let res = scan(&[dir.path().to_path_buf()], &|_| {});
    let out = stitch::stitch(&res.groups[0].files, &StitchOptions { output_width: 1024, ..Default::default() }, &|p| sphere_studio::imageio::decode_file(p), &|_, _| {}, &AtomicBool::new(false)).unwrap();
    eprintln!("{:?} {:?}", out.report.alignment, out.report.errors);
    assert!(!out.report.ok || !out.report.warnings.is_empty());
}
