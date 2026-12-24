//! Genera i file di test in una cartella (predefinita: ./testdata).
//! Uso: cargo run --release --bin gen_testdata -- <cartella>
use sphere_studio::gpano::{build_gpano_xmp, GPanoInput};
use sphere_studio::imageio;
use sphere_studio::jpegmeta::{build_exif, xmp_segment, ExifInput};
use sphere_studio::testdata::*;
use sphere_studio::types::PanoCrop;
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "testdata".into()));
    std::fs::create_dir_all(&out)?;
    let t = std::time::Instant::now();
    println!("Genero il mondo sintetico 8192x4096…");
    let world = make_world(8192);
    // Scatti a metà risoluzione del Mini 4 Pro (4032x3024) per contenere le dimensioni.
    let spec = ShotSpec { w: 2016, h: 1512, focal35: 24.0, meta_noise: 1.0, exposure_jitter: 0.12 };
    println!("Set Sphere completo (26 scatti)…");
    let poses = write_sphere_set(&world, &out.join("DJI_Sphere_completo/PANORAMA/100_0001"), &spec, &[], 7)?;
    std::fs::write(out.join("DJI_Sphere_completo/pose_reali.json"), serde_json::to_string_pretty(&poses)?)?;
    println!("Set Sphere incompleto (mancano 3 scatti all'orizzonte)…");
    write_sphere_set(&world, &out.join("DJI_Sphere_incompleto/PANORAMA/100_0002"), &spec, &[2, 3, 4], 9)?;

    let exif = |w: u32, h: u32| {
        build_exif(&ExifInput {
            make: Some("DJI".into()),
            model: Some("FC8482".into()),
            software: Some("DJI Fly".into()),
            date_time: Some(chrono::NaiveDate::from_ymd_opt(2026, 6, 14).unwrap().and_hms_opt(18, 40, 0).unwrap()),
            width: Some(w),
            height: Some(h),
            focal_length: None,
            focal_length_35: None,
            gps: Some((46.0037, 8.9511, Some(352.4))),
        })
    };
    println!("Panorama DJI già assemblato (4096x2048, senza GPano)…");
    let p4 = imageio::resize(&world, 4096, 2048);
    std::fs::write(out.join("DJI_0100_panorama_assemblato.JPG"), imageio::encode_jpeg(&p4, 90, &[exif(4096, 2048)])?)?;

    println!("Panorama ritagliato con GPano…");
    let crop_img = image::imageops::crop_imm(&p4, 0, 512, 4096, 1200).to_image();
    let crop = PanoCrop { full_w: 4096, full_h: 2048, crop_w: 4096, crop_h: 1200, left: 0, top: 512 };
    let xmp = build_gpano_xmp(&GPanoInput { crop, heading: 0.0, initial_view: None, source_count: None, first_photo_date: None });
    std::fs::write(out.join("panorama_ritagliato_gpano.jpg"), imageio::encode_jpeg(&crop_img, 90, &[exif(4096, 1200), xmp_segment(&xmp)])?)?;

    println!("Panorama TIFF e PNG (2048x1024)…");
    let p2 = imageio::resize(&world, 2048, 1024);
    std::fs::write(out.join("panorama_2048.tif"), imageio::encode_tiff(&p2, None, true)?)?;
    std::fs::write(out.join("panorama_2048.png"), imageio::encode_png(&p2, None)?)?;

    println!("Fotografia normale (non panoramica)…");
    let photo = render_shot(&world, 2016, 1512, 24.0, Pose { yaw: 30.0, pitch: -10.0, roll: 0.0 }, 1.0);
    std::fs::write(out.join("DJI_0200_foto_normale.JPG"), imageio::encode_jpeg(&photo, 90, &[exif(2016, 1512)])?)?;
    std::fs::write(out.join("non_immagine.jpg"), b"questo non e' un jpeg")?;
    println!("Fatto in {:.1}s → {}", t.elapsed().as_secs_f64(), out.display());
    Ok(())
}
