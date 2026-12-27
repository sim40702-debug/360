//! Esportazione: JPG 360° (EXIF + XMP GPano), TIFF, PNG, MP4 360° (H.264/H.265 + metadati sferici),
//! pacchetto HTML autonomo (con ZIP opzionale).
use crate::equirect;
use crate::gpano::{build_gpano_xmp, GPanoInput};
use crate::imageio;
use crate::jpegmeta;
use crate::library::Library;
use crate::mp4meta;
use crate::types::*;
use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use image::RgbImage;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

pub const STANDALONE_VIEWER_JS: &str = include_str!("../assets/viewer-standalone.js");

pub struct Prepared {
    pub img: RgbImage,
    pub crop: PanoCrop,
    pub heading: f64,
    pub view: InitialView,
}

/// Immagine finale da esportare: modifiche applicate, eventuale ridimensionamento e completamento a 360x180.
pub fn prepare(lib: &Library, p: &Project, apply_edits: bool, width: Option<u32>, pad: bool) -> Result<Prepared> {
    let mut img = lib.load_master(p)?;
    let mut crop = p.crop;
    if img.width() != crop.crop_w {
        crop = crop.scaled_to(img.width(), img.height());
    }
    let mut heading = p.heading;
    let mut view = p.view;
    if apply_edits && !p.edits.is_identity() {
        let (i, c) = equirect::apply_edits(&img, &crop, &p.edits);
        img = i;
        crop = c;
        heading = (p.heading + p.edits.yaw).rem_euclid(360.0);
    } else if !apply_edits {
        view.yaw += p.edits.yaw;
    }
    if pad && !crop.is_full() {
        let (i, c) = equirect::pad_to_full(&img, &crop);
        img = i;
        crop = c;
    }
    if let Some(w) = width.filter(|w| *w >= 256) {
        let (i, c) = equirect::resize_pano(&img, &crop, w / 2 * 2);
        img = i;
        crop = c;
    }
    Ok(Prepared { img, crop, heading, view })
}

fn gpano_for(p: &Project, prep: &Prepared) -> String {
    build_gpano_xmp(&GPanoInput {
        crop: prep.crop,
        heading: prep.heading,
        initial_view: Some(prep.view),
        source_count: if p.sources.is_empty() { None } else { Some(p.sources.len() as u32) },
        first_photo_date: p.capture_date.clone(),
    })
}

fn exif_for(lib: &Library, p: &Project, prep: &Prepared, preserve: bool) -> Vec<u8> {
    let (w, h) = prep.img.dimensions();
    let from_master = if preserve && p.master_format == "jpeg" {
        std::fs::read(lib.file_path(p, &p.master_file)).ok().and_then(|b| jpegmeta::get_exif(&b)).map(|e| jpegmeta::sanitize_exif(&e, w, h))
    } else {
        None
    };
    from_master.unwrap_or_else(|| {
        jpegmeta::build_exif(&jpegmeta::ExifInput {
            model: p.camera_model.clone(),
            software: Some("Sphere Studio".into()),
            date_time: p.capture_date.as_deref().and_then(|d| chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%dT%H:%M:%S").ok()),
            width: Some(w),
            height: Some(h),
            gps: if preserve { p.gps.map(|g| (g.lat, g.lon, g.alt)) } else { None },
            ..Default::default()
        })
    })
}

pub fn export_image(lib: &Library, p: &Project, o: &ExportOptions, progress: &dyn Fn(f64, &str)) -> Result<PathBuf> {
    progress(0.05, "preparazione");
    let pad = o.pad_to_full.unwrap_or(false);
    let prep = prepare(lib, p, o.apply_edits, o.width, pad)?;
    progress(0.55, "codifica");
    let xmp = gpano_for(p, &prep);
    let dest = PathBuf::from(&o.destination);
    let bytes = match o.format.as_str() {
        "jpg" => {
            let exif = exif_for(lib, p, &prep, o.preserve_exif.unwrap_or(false));
            imageio::encode_jpeg(&prep.img, o.jpeg_quality.unwrap_or(92), &[exif, jpegmeta::xmp_segment(&xmp)])?
        }
        "tiff" => imageio::encode_tiff(&prep.img, Some(&xmp), o.tiff_compression.as_deref() != Some("none"))?,
        "png" => imageio::encode_png(&prep.img, Some(&xmp))?,
        f => bail!("formato non gestito: {f}"),
    };
    progress(0.9, "scrittura");
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    imageio::write_atomic(&dest, &bytes)?;
    progress(1.0, "completato");
    Ok(dest)
}

// ----------------------------------------------------------------------------- HTML

fn sanitize_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "panorama".into() } else { n.chars().take(80).collect() }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn index_html(title: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="it">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta http-equiv="Content-Security-Policy" content="default-src 'self' 'unsafe-inline' data: blob:; img-src 'self' data: blob:">
<title>{t}</title>
<style>
html,body{{margin:0;height:100%;background:#0d0f12;color:#e8eaed;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;overflow:hidden}}
#pano{{position:fixed;inset:0}}
</style>
</head>
<body>
<div id="pano" aria-label="{t}"></div>
<noscript>Per navigare il panorama a 360° attiva JavaScript nel browser.</noscript>
<script src="pano-data.js"></script>
<script src="viewer.js"></script>
<script>DSSViewer.mount(document.getElementById('pano'), window.__PANO__);</script>
</body>
</html>
"#,
        t = html_escape(title)
    )
}

pub fn export_html(lib: &Library, p: &Project, o: &ExportOptions, progress: &dyn Fn(f64, &str)) -> Result<Vec<PathBuf>> {
    progress(0.05, "preparazione");
    let max_w = o.html_max_width.unwrap_or(8192).clamp(1024, 16384);
    let mut prep = prepare(lib, p, o.apply_edits, None, false)?;
    if prep.crop.full_w > max_w {
        let (i, c) = equirect::resize_pano(&prep.img, &prep.crop, max_w);
        prep.img = i;
        prep.crop = c;
    }
    progress(0.5, "codifica");
    let title = o.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| p.name.clone());
    let xmp = gpano_for(p, &prep);
    let jpg = imageio::encode_jpeg(&prep.img, o.jpeg_quality.unwrap_or(88), &[jpegmeta::xmp_segment(&xmp)])?;
    let base = PathBuf::from(&o.destination);
    let folder = base.join(sanitize_name(&title));
    if folder.exists() {
        bail!("La cartella {} esiste già: scegli un'altra destinazione o rinomina.", folder.display());
    }
    std::fs::create_dir_all(&folder)?;
    let data = serde_json::json!({
        "title": title,
        "src": format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&jpg)),
        "crop": prep.crop,
        "view": prep.view,
        "generator": format!("Sphere Studio {}", env!("CARGO_PKG_VERSION")),
    });
    progress(0.75, "scrittura");
    std::fs::write(folder.join("pano-data.js"), format!("window.__PANO__ = {};\n", data))?;
    std::fs::write(folder.join("viewer.js"), STANDALONE_VIEWER_JS)?;
    std::fs::write(folder.join("index.html"), index_html(&title))?;
    std::fs::write(folder.join("panorama.jpg"), &jpg)?;
    std::fs::write(
        folder.join("LEGGIMI.txt"),
        format!(
            "{title}\r\n\r\nApri index.html con un doppio clic: il panorama a 360° si naviga nel browser (Chrome, Edge, Safari, Firefox), senza connessione Internet.\r\nTrascina con il mouse o le dita per guardarti intorno, rotella o pizzico per lo zoom, F per lo schermo intero.\r\n\r\npanorama.jpg è l'immagine equirettangolare con metadati GPano, apribile anche in altri visualizzatori 360°.\r\n\r\nCreato con Sphere Studio.\r\n"
        ),
    )?;
    let mut outs = vec![folder.join("index.html")];
    if o.zip.unwrap_or(false) {
        progress(0.85, "zip");
        let zip_path = base.join(format!("{}.zip", sanitize_name(&title)));
        write_zip(&folder, &zip_path)?;
        outs.push(zip_path);
    }
    progress(1.0, "completato");
    Ok(outs)
}

pub fn write_zip(folder: &Path, zip_path: &Path) -> Result<()> {
    let f = std::fs::File::create(zip_path)?;
    let mut z = zip::ZipWriter::new(f);
    let root = folder.file_name().unwrap().to_string_lossy().into_owned();
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for e in std::fs::read_dir(folder)? {
        let e = e?;
        if e.file_type()?.is_file() {
            let name = format!("{}/{}", root, e.file_name().to_string_lossy());
            // le immagini JPEG sono già compresse
            let o = if name.ends_with(".jpg") { opts.compression_method(zip::CompressionMethod::Stored) } else { opts };
            z.start_file(name, o)?;
            z.write_all(&std::fs::read(e.path())?)?;
        }
    }
    z.finish()?;
    Ok(())
}

// ----------------------------------------------------------------------------- MP4

/// Percorso del binario ffmpeg (sidecar accanto all'eseguibile, oppure src-tauri/binaries in sviluppo).
pub fn ffmpeg_path() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            cands.push(d.join(exe_name));
        }
    }
    let triple = env!("TARGET_TRIPLE");
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries").join(format!("ffmpeg-{triple}{}", if cfg!(windows) { ".exe" } else { "" }));
    cands.push(dev);
    cands.into_iter().find(|p| p.is_file())
}

#[allow(unused_mut)]
fn ffmpeg_cmd(path: &Path) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

pub fn ffmpeg_info() -> (Option<PathBuf>, bool, Option<String>) {
    let Some(p) = ffmpeg_path() else { return (None, false, None) };
    let enc = ffmpeg_cmd(&p).args(["-hide_banner", "-encoders"]).output().ok();
    let h265 = enc.map(|o| {
        let s = String::from_utf8_lossy(&o.stdout).into_owned();
        s.contains("libx265") || s.contains("hevc_videotoolbox")
    }).unwrap_or(false);
    let ver = ffmpeg_cmd(&p)
        .arg("-version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.to_string()));
    (Some(p), h265, ver)
}

pub fn export_mp4(lib: &Library, projects: &[Project], o: &ExportOptions, progress: &dyn Fn(f64, &str), cancel: &AtomicBool) -> Result<(PathBuf, Vec<String>)> {
    let ff = ffmpeg_path().ok_or_else(|| anyhow!("ffmpeg non trovato: l'esportazione MP4 non è disponibile in questa installazione."))?;
    if projects.is_empty() {
        bail!("Nessun panorama selezionato");
    }
    let mut warnings = Vec::new();
    let codec = o.codec.clone().unwrap_or_else(|| "h264".into());
    let cap = if codec == "h265" { 8192 } else { 4096 };
    let mut width = o.width.unwrap_or(3840).min(cap);
    if Some(width) != o.width && o.width.is_some() {
        warnings.push(format!("Risoluzione limitata a {cap} px per la compatibilità dei lettori con {}.", codec.to_uppercase()));
    }
    width = width / 16 * 16;
    let height = width / 2;
    let fps = o.fps.unwrap_or(30).clamp(10, 60);
    let seg = o.seconds_per_pano.unwrap_or(20.0).clamp(2.0, 600.0);
    let cf = if projects.len() > 1 { o.crossfade.unwrap_or(1.5).clamp(0.0, seg / 2.0) } else { 0.0 };
    let rot = o.rotation_deg_per_sec.unwrap_or(0.0);
    let total = projects.len() as f64 * seg - (projects.len() as f64 - 1.0) * cf;

    let tmp = tempdir_in_cache()?;
    let mut args: Vec<String> = vec!["-hide_banner".into(), "-y".into(), "-nostats".into(), "-progress".into(), "pipe:1".into()];
    for (i, p) in projects.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            bail!("annullato");
        }
        progress(0.02 + 0.2 * i as f64 / projects.len() as f64, "preparazione");
        let prep = prepare(lib, p, o.apply_edits, Some(width.max(1024)), true)?;
        let img = if prep.img.width() != width { imageio::resize(&prep.img, width, height) } else { prep.img };
        let f = tmp.join(format!("frame_{i}.jpg"));
        std::fs::write(&f, imageio::encode_jpeg(&img, 95, &[])?)?;
        args.extend(["-loop", "1", "-framerate"].iter().map(|s| s.to_string()));
        args.push(fps.to_string());
        args.push("-t".into());
        args.push(format!("{seg:.3}"));
        args.push("-i".into());
        args.push(f.to_string_lossy().into_owned());
    }
    let speed = rot / 360.0 / fps as f64;
    let mut filter = String::new();
    for i in 0..projects.len() {
        filter.push_str(&format!("[{i}:v]scale={width}:{height}:flags=lanczos,setsar=1"));
        if speed.abs() > 1e-9 {
            filter.push_str(&format!(",scroll=horizontal={speed:.8}"));
        }
        filter.push_str(&format!(",fps={fps},format=yuv420p[v{i}];"));
    }
    let mut last = "v0".to_string();
    for i in 1..projects.len() {
        let out = format!("x{i}");
        let offset = i as f64 * (seg - cf);
        if cf > 0.0 {
            filter.push_str(&format!("[{last}][v{i}]xfade=transition=fade:duration={cf:.3}:offset={offset:.3}[{out}];"));
        } else {
            filter.push_str(&format!("[{last}][v{i}]concat=n=2:v=1:a=0[{out}];"));
        }
        last = out;
    }
    filter.push_str(&format!("[{last}]null[vout]"));
    args.extend(["-filter_complex".into(), filter, "-map".into(), "[vout]".into()]);
    if cfg!(target_os = "macos") {
        // macOS: codificatori di sistema (VideoToolbox), così ffmpeg resta LGPL e ridistribuibile
        let h265 = codec == "h265";
        let bpp = if h265 { 0.10 } else { 0.16 };
        let bitrate = (width as f64 * height as f64 * fps as f64 * bpp) as u64;
        args.extend(["-c:v", if h265 { "hevc_videotoolbox" } else { "h264_videotoolbox" }, "-allow_sw", "1", "-b:v"].iter().map(|s| s.to_string()));
        args.push(bitrate.to_string());
        args.extend(if h265 { ["-tag:v", "hvc1"] } else { ["-profile:v", "high"] }.iter().map(|s| s.to_string()));
    } else if codec == "h265" {
        args.extend(["-c:v", "libx265", "-preset", "medium", "-crf", "20", "-tag:v", "hvc1", "-x265-params", "log-level=error"].iter().map(|s| s.to_string()));
    } else {
        args.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-profile:v", "high"].iter().map(|s| s.to_string()));
    }
    args.extend(["-pix_fmt", "yuv420p", "-r"].iter().map(|s| s.to_string()));
    args.push(fps.to_string());
    args.push("-t".into());
    args.push(format!("{total:.3}"));
    let raw = tmp.join("encoded.mp4");
    args.push(raw.to_string_lossy().into_owned());

    let mut child = ffmpeg_cmd(&ff).args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).spawn().context("avvio di ffmpeg")?;
    let stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::BufReader::new(stderr), &mut s);
        s
    });
    let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    for line in stdout.lines() {
        let line = line.unwrap_or_default();
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            break;
        }
        if let Some(v) = line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms=")) {
            if let Ok(us) = v.trim().parse::<f64>() {
                progress(0.22 + 0.7 * (us / 1e6 / total).clamp(0.0, 1.0), "codifica video");
            }
        }
    }
    let status = child.wait()?;
    let err = err_thread.join().unwrap_or_default();
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(&tmp);
        bail!("annullato");
    }
    if !status.success() {
        let _ = std::fs::remove_dir_all(&tmp);
        let tail: Vec<&str> = err.lines().rev().take(6).collect();
        bail!("ffmpeg non è riuscito a creare il video: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" | "));
    }
    progress(0.94, "metadati 360°");
    let mp4 = std::fs::read(&raw)?;
    let out = mp4meta::inject_spherical(&mp4)?;
    let (v1, v2) = mp4meta::has_spherical(&out);
    if !(v1 && v2) {
        bail!("Impossibile scrivere i metadati sferici nel video");
    }
    let dest = PathBuf::from(&o.destination);
    imageio::write_atomic(&dest, &out)?;
    let _ = std::fs::remove_dir_all(&tmp);
    progress(1.0, "completato");
    Ok((dest, warnings))
}

fn tempdir_in_cache() -> Result<PathBuf> {
    let d = std::env::temp_dir().join(format!("sphere-studio-app-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
