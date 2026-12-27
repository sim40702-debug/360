//! Test di integrazione: libreria, importazione e tutte le esportazioni con verifica dei metadati.
use sphere_studio::export;
use sphere_studio::library::Library;
use sphere_studio::metadata::read_meta;
use sphere_studio::types::*;
use sphere_studio::{gpano, imageio, jpegmeta, mp4meta, testdata};
use std::sync::atomic::AtomicBool;

fn opts(format: &str, dest: &std::path::Path) -> ExportOptions {
    ExportOptions {
        format: format.into(), project_ids: vec![], destination: dest.to_string_lossy().into(), apply_edits: true,
        width: None, jpeg_quality: Some(90), tiff_compression: None, pad_to_full: None, preserve_exif: Some(true),
        codec: None, fps: Some(24), seconds_per_pano: Some(2.0), rotation_deg_per_sec: Some(20.0), crossfade: Some(0.5),
        zip: Some(true), html_max_width: None, title: Some("Test panorama".into()),
    }
}

fn setup() -> (tempfile::TempDir, Library, Project, Project) {
    let dir = tempfile::tempdir().unwrap();
    let world = imageio::resize(&testdata::make_world(2048), 2048, 1024);
    let exif = jpegmeta::build_exif(&jpegmeta::ExifInput { make: Some("DJI".into()), model: Some("FC8482".into()), gps: Some((46.0, 8.95, Some(300.0))), ..Default::default() });
    let src = dir.path().join("DJI_pano.JPG");
    std::fs::write(&src, imageio::encode_jpeg(&world, 90, &[exif]).unwrap()).unwrap();
    let before = std::fs::read(&src).unwrap();
    // panorama ritagliato con GPano
    let crop_img = image::imageops::crop_imm(&world, 0, 256, 2048, 512).to_image();
    let crop = PanoCrop { full_w: 2048, full_h: 1024, crop_w: 2048, crop_h: 512, left: 0, top: 256 };
    let xmp = gpano::build_gpano_xmp(&gpano::GPanoInput { crop, heading: 0.0, initial_view: None, source_count: None, first_photo_date: None });
    let src2 = dir.path().join("cropped.jpg");
    std::fs::write(&src2, imageio::encode_jpeg(&crop_img, 90, &[jpegmeta::xmp_segment(&xmp)]).unwrap()).unwrap();

    let lib = Library::open(&dir.path().join("lib")).unwrap();
    let m = read_meta(&src).unwrap();
    assert_eq!(m.kind, FileKind::Equirect);
    assert!(m.gps.is_some());
    let p = lib.import_panorama(&m, false).unwrap();
    assert_eq!(std::fs::read(&src).unwrap(), before, "l'originale non deve cambiare");
    let m2 = read_meta(&src2).unwrap();
    assert_eq!(m2.kind, FileKind::Equirect);
    let p2 = lib.import_panorama(&m2, false).unwrap();
    assert_eq!(p2.crop, crop);
    (dir, lib, p, p2)
}

fn check_gpano(path: &std::path::Path, expect: PanoCrop) {
    let m = read_meta(path).unwrap();
    let g = m.gpano.expect("GPano presente");
    assert_eq!(g.projection.as_deref(), Some("equirectangular"));
    assert_eq!(g.crop, Some(expect), "{}", path.display());
}

#[test]
fn nessuna_connessione_di_base() {
    assert!(!Settings::default().check_updates_on_start);
}

#[test]
fn library_crud() {
    let (_d, lib, p, p2) = setup();
    assert_eq!(lib.count().unwrap(), 2);
    let r = lib.rename(&p.id, "Lago al tramonto").unwrap();
    assert_eq!(r.name, "Lago al tramonto");
    let found = lib.list(&LibraryQuery { search: Some("tramonto".into()), ..Default::default() }).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(lib.list(&LibraryQuery { gps: Some("with".into()), ..Default::default() }).unwrap().len(), 1);
    lib.update_view(&p2.id, Edits { yaw: 10.0, ..Default::default() }, InitialView { yaw: 5.0, pitch: 0.0, fov: 80.0 }).unwrap();
    assert_eq!(lib.get(&p2.id).unwrap().edits.yaw, 10.0);
    lib.delete(&p2.id).unwrap();
    assert_eq!(lib.count().unwrap(), 1);
}

#[test]
fn cartelle_della_libreria() {
    let (_d, lib, p, p2) = setup();
    let in_folder = |f: i64| lib.list(&LibraryQuery { folder: Some(f), ..Default::default() }).unwrap().into_iter().map(|p| p.id).collect::<Vec<_>>();
    // caratteri vietati nei percorsi di Windows: qui sono ammessi, la cartella non esiste su disco
    let a = lib.folder_create("  Lago: estate/2026?  ").unwrap();
    assert_eq!(a.name, "Lago: estate/2026?");
    let b = lib.folder_create("Città").unwrap();
    assert!(lib.folder_create("CITTÀ").is_err(), "nome doppio");
    assert!(lib.folder_create("   ").is_err(), "nome vuoto");
    assert_eq!(in_folder(0).len(), 2);

    lib.move_to_folder(&[p.id.clone()], Some(a.id)).unwrap();
    assert_eq!(in_folder(a.id), vec![p.id.clone()]);
    assert_eq!(in_folder(0), vec![p2.id.clone()]);
    assert!(lib.move_to_folder(&[p2.id.clone()], Some(999)).is_err());
    // le altre modifiche non perdono la cartella
    lib.rename(&p.id, "Nuovo nome").unwrap();
    lib.update_view(&p.id, Edits::default(), InitialView::default()).unwrap();
    assert_eq!(lib.get(&p.id).unwrap().folder_id, Some(a.id));

    lib.folder_rename(b.id, "città").unwrap();
    assert!(lib.folder_rename(b.id, &a.name).is_err());
    let f = lib.folders().unwrap();
    assert_eq!(f.iter().map(|f| (f.name.as_str(), f.count)).collect::<Vec<_>>(), vec![("città", 0), ("Lago: estate/2026?", 1)]);

    // eliminare la cartella non elimina i panorami
    lib.folder_delete(a.id).unwrap();
    assert_eq!(lib.count().unwrap(), 2);
    assert_eq!(in_folder(0).len(), 2);
    assert!(lib.file_path(&p, &p.master_file).exists());
    lib.move_to_folder(&[p.id.clone()], Some(b.id)).unwrap();
    lib.move_to_folder(&[p.id.clone()], None).unwrap();
    assert_eq!(lib.get(&p.id).unwrap().folder_id, None);
}

#[test]
fn export_jpg_tiff_png_with_gpano() {
    let (d, lib, p, p2) = setup();
    for (fmt, ext) in [("jpg", "jpg"), ("tiff", "tif"), ("png", "png")] {
        let dest = d.path().join(format!("out.{ext}"));
        export::export_image(&lib, &p, &opts(fmt, &dest), &|_, _| {}).unwrap();
        check_gpano(&dest, PanoCrop::full(2048, 1024));
        let img = imageio::decode_file(&dest).unwrap();
        assert_eq!(img.dimensions(), (2048, 1024));
    }
    // EXIF preservato (GPS) nel JPG
    let m = read_meta(&d.path().join("out.jpg")).unwrap();
    assert!(m.gps.is_some());
    // senza scelta esplicita il JPG non contiene la posizione, ma conserva la fotocamera
    let mut o = opts("jpg", &d.path().join("no_gps.jpg"));
    o.preserve_exif = None;
    export::export_image(&lib, &p, &o, &|_, _| {}).unwrap();
    let m = read_meta(&d.path().join("no_gps.jpg")).unwrap();
    assert!(m.gps.is_none());
    assert_eq!(m.model.as_deref(), Some("FC8482"));
    // panorama ritagliato: crop mantenuto, oppure completato a 360x180
    let dest = d.path().join("crop.jpg");
    export::export_image(&lib, &p2, &opts("jpg", &dest), &|_, _| {}).unwrap();
    check_gpano(&dest, p2.crop);
    let mut o = opts("jpg", &d.path().join("crop_full.jpg"));
    o.pad_to_full = Some(true);
    export::export_image(&lib, &p2, &o, &|_, _| {}).unwrap();
    check_gpano(&d.path().join("crop_full.jpg"), PanoCrop::full(2048, 1024));
    // ridimensionamento
    let mut o = opts("jpg", &d.path().join("small.jpg"));
    o.width = Some(1024);
    export::export_image(&lib, &p2, &o, &|_, _| {}).unwrap();
    check_gpano(&d.path().join("small.jpg"), PanoCrop { full_w: 1024, full_h: 512, crop_w: 1024, crop_h: 256, left: 0, top: 128 });
}

#[test]
fn export_html_package_and_zip() {
    let (d, lib, p, _) = setup();
    let outs = export::export_html(&lib, &p, &opts("html", d.path()), &|_, _| {}).unwrap();
    let folder = outs[0].parent().unwrap();
    for f in ["index.html", "viewer.js", "pano-data.js", "panorama.jpg", "LEGGIMI.txt"] {
        assert!(folder.join(f).is_file(), "{f}");
    }
    let html = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(!html.contains("http://") && !html.contains("https://"), "nessuna dipendenza da Internet");
    let data = std::fs::read_to_string(folder.join("pano-data.js")).unwrap();
    assert!(data.contains("data:image/jpeg;base64,"));
    assert!(outs[1].extension().unwrap() == "zip" && std::fs::metadata(&outs[1]).unwrap().len() > 1000);
    // copia facoltativa per la verifica manuale nel browser
    if let Ok(keep) = std::env::var("SPHERE_TEST_OUT") {
        let dst = std::path::Path::new(&keep).join("html");
        std::fs::create_dir_all(&dst).unwrap();
        for e in std::fs::read_dir(folder).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), dst.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn export_mp4_with_spherical_metadata() {
    if export::ffmpeg_path().is_none() {
        eprintln!("ffmpeg assente: test saltato");
        return;
    }
    let (d, lib, p, p2) = setup();
    for codec in ["h264", "h265"] {
        let dest = d.path().join(format!("video_{codec}.mp4"));
        let mut o = opts("mp4", &dest);
        o.codec = Some(codec.into());
        o.width = Some(1024);
        let (out, _) = export::export_mp4(&lib, &[p.clone(), p2.clone()], &o, &|_, _| {}, &AtomicBool::new(false)).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(mp4meta::has_spherical(&bytes), (true, true));
        // ffmpeg deve rileggere il file e riconoscere la proiezione sferica
        let o = std::process::Command::new(export::ffmpeg_path().unwrap()).args(["-hide_banner", "-i"]).arg(&out).output().unwrap();
        let info = String::from_utf8_lossy(&o.stderr);
        eprintln!("{info}");
        assert!(info.contains("spherical") || info.contains("equirectangular"), "metadati sferici non riconosciuti da ffmpeg");
        assert!(info.contains("1024x512"));
    }
}
