//! Livello applicativo Tauri: comandi, job in background, protocollo `dss://` per le immagini locali.
use crate::export;
use crate::imageio;
use crate::library::Library;
use crate::metadata::read_meta;
use crate::scan;
use crate::stitch;
use crate::types::*;
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub lib: Library,
    pub cache: PathBuf,
    pub settings_path: PathBuf,
    pub settings: Mutex<Settings>,
    pub jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// file che l'utente ha selezionato: solo questi possono essere letti per le miniature
    pub allowed: Mutex<HashSet<PathBuf>>,
    pub pending_open: Mutex<Vec<String>>,
}

type Res<T> = std::result::Result<T, String>;
fn e2s(e: anyhow::Error) -> String {
    format!("{e:#}")
}

// ----------------------------------------------------------------------------- job

fn emit(app: &AppHandle, ev: &JobEvent) {
    let _ = app.emit("job", ev);
}

/// Avvia un job su un thread dedicato con avanzamento, annullamento e risultato.
fn spawn_job<F>(app: &AppHandle, state: &AppState, kind: &str, label: String, f: F) -> String
where
    F: FnOnce(&(dyn Fn(f64, &str) + Sync), &AtomicBool) -> Result<serde_json::Value> + Send + 'static,
{
    let id = uuid::Uuid::new_v4().simple().to_string()[..10].to_string();
    let cancel = Arc::new(AtomicBool::new(false));
    state.jobs.lock().insert(id.clone(), cancel.clone());
    let app2 = app.clone();
    let (id2, kind2) = (id.clone(), kind.to_string());
    std::thread::Builder::new()
        .name(format!("job-{kind}"))
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let base = JobEvent { id: id2.clone(), kind: kind2, label, progress: 0.0, stage: "avvio".into(), state: "running".into(), error: None, result: None };
            emit(&app2, &base);
            let last = Mutex::new((Instant::now(), -1.0f64));
            let progress = |p: f64, stage: &str| {
                let mut l = last.lock();
                if l.0.elapsed().as_millis() >= 80 || (p - l.1).abs() > 0.05 || p >= 1.0 {
                    *l = (Instant::now(), p);
                    emit(&app2, &JobEvent { progress: p.clamp(0.0, 1.0), stage: stage.into(), ..base.clone() });
                }
            };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&progress, &cancel)));
            let ev = match res {
                Ok(Ok(v)) => JobEvent { progress: 1.0, stage: "completato".into(), state: "done".into(), result: Some(v), ..base.clone() },
                Ok(Err(e)) if cancel.load(Ordering::Relaxed) => {
                    let _ = e;
                    JobEvent { state: "cancelled".into(), stage: "annullato".into(), ..base.clone() }
                }
                Ok(Err(e)) => JobEvent { state: "error".into(), error: Some(e2s(e)), ..base.clone() },
                Err(_) => JobEvent { state: "error".into(), error: Some("Errore interno imprevisto durante l'elaborazione.".into()), ..base.clone() },
            };
            emit(&app2, &ev);
            if let Some(s) = app2.try_state::<AppState>() {
                s.jobs.lock().remove(&id2);
            }
        })
        .expect("thread");
    id
}

#[tauri::command]
pub fn job_cancel(state: State<AppState>, id: String) -> bool {
    if let Some(c) = state.jobs.lock().get(&id) {
        c.store(true, Ordering::Relaxed);
        true
    } else {
        false
    }
}

// ----------------------------------------------------------------------------- info & impostazioni

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<AppState>) -> serde_json::Value {
    let (ff, h265, ver) = export::ffmpeg_info();
    // pagina delle release ricavata dall'endpoint di aggiornamento (…/releases/latest/download/latest.json)
    let releases_url = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.get(0))
        .and_then(|e| e.as_str())
        .and_then(|e| e.split("/latest/download/").next())
        .filter(|u| u.starts_with("https://github.com/") && !u.contains("OWNER/REPO"))
        .map(|u| u.to_string());
    json!({
        "releasesUrl": releases_url,
        "version": app.package_info().version.to_string(),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "libraryPath": state.lib.root,
        "cachePath": state.cache,
        "projects": state.lib.count().unwrap_or(0),
        "threads": rayon::current_num_threads(),
        "ffmpeg": { "available": ff.is_some(), "h265": h265, "version": ver },
    })
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().clone()
}

#[tauri::command]
pub fn set_settings(state: State<AppState>, settings: Settings) -> Res<Settings> {
    let mut s = settings;
    s.stitch_width = s.stitch_width.clamp(1024, 16384);
    s.blend_sharpness = s.blend_sharpness.clamp(1.0, 8.0);
    s.jpeg_quality = s.jpeg_quality.clamp(50, 100);
    std::fs::write(&state.settings_path, serde_json::to_vec_pretty(&s).unwrap()).map_err(|e| e.to_string())?;
    *state.settings.lock() = s.clone();
    Ok(s)
}

#[tauri::command]
pub fn take_pending_open(state: State<AppState>) -> Vec<String> {
    std::mem::take(&mut *state.pending_open.lock())
}

#[tauri::command]
pub fn clear_cache(state: State<AppState>) -> Res<u64> {
    let mut n = 0u64;
    if let Ok(rd) = std::fs::read_dir(&state.cache) {
        for e in rd.flatten() {
            if e.path().is_file() {
                n += e.metadata().map(|m| m.len()).unwrap_or(0);
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(n)
}

// ----------------------------------------------------------------------------- importazione

fn allow(state: &AppState, paths: &[String]) {
    let mut a = state.allowed.lock();
    for p in paths {
        a.insert(PathBuf::from(p));
    }
}

#[tauri::command]
pub fn scan_start(app: AppHandle, state: State<AppState>, paths: Vec<String>) -> String {
    let inputs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let app2 = app.clone();
    spawn_job(&app, &state, "scan", "Analisi dei file".into(), move |progress, _| {
        let res = scan::scan(&inputs, &|p| progress(p, "lettura metadati"));
        if let Some(s) = app2.try_state::<AppState>() {
            let all: Vec<String> = res.panoramas.iter().chain(res.others.iter()).map(|m| m.path.clone()).chain(res.groups.iter().flat_map(|g| g.files.iter().map(|m| m.path.clone()))).collect();
            allow(&s, &all);
        }
        Ok(serde_json::to_value(res)?)
    })
}

/// Miniatura in cache per un file selezionato dall'utente. Restituisce il nome del file in cache.
#[tauri::command]
pub async fn thumbnail(state: State<'_, AppState>, path: String) -> Res<String> {
    let p = PathBuf::from(&path);
    if !state.allowed.lock().contains(&p) {
        return Err("file non autorizzato".into());
    }
    let md = std::fs::metadata(&p).map_err(|e| e.to_string())?;
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut h);
        md.len().hash(&mut h);
        md.modified().ok().hash(&mut h);
        format!("t{:016x}.jpg", h.finish())
    };
    let out = state.cache.join(&key);
    if out.is_file() {
        return Ok(key);
    }
    tauri::async_runtime::spawn_blocking(move || -> Result<String> {
        let img = imageio::decode_file(&p)?;
        let w = 384u32.min(img.width());
        let h = ((img.height() as f64 * w as f64 / img.width() as f64).round() as u32).max(1);
        let t = imageio::resize(&img, w, h);
        std::fs::write(&out, imageio::encode_jpeg(&t, 80, &[])?)?;
        Ok(key)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(e2s)
}

#[tauri::command]
pub fn import_start(app: AppHandle, state: State<AppState>, paths: Vec<String>, force_partial: bool) -> String {
    let app2 = app.clone();
    spawn_job(&app, &state, "import", format!("Importazione di {} panorami", paths.len()), move |progress, cancel| {
        let s = app2.state::<AppState>();
        let mut projects = Vec::new();
        let mut errors = Vec::new();
        for (i, p) in paths.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            progress(i as f64 / paths.len() as f64, "importazione");
            match read_meta(Path::new(p)).and_then(|m| s.lib.import_panorama(&m, force_partial)) {
                Ok(pr) => projects.push(pr),
                Err(e) => errors.push(json!({ "path": p, "message": e2s(e) })),
            }
        }
        Ok(json!({ "projects": projects, "errors": errors }))
    })
}

// ----------------------------------------------------------------------------- assemblaggio

fn metas_for(files: &[String]) -> Result<Vec<ImageMeta>> {
    use rayon::prelude::*;
    files.par_iter().map(|f| read_meta(Path::new(f))).collect()
}

#[tauri::command]
pub fn stitch_check(files: Vec<String>, options: StitchOptions) -> Res<serde_json::Value> {
    let metas = metas_for(&files).map_err(e2s)?;
    Ok(json!({ "coverage": stitch::check_set(&metas, &options), "footprints": stitch::footprints(&metas, &options) }))
}

#[tauri::command]
pub fn stitch_start(app: AppHandle, state: State<AppState>, files: Vec<String>, options: StitchOptions, preview: bool) -> String {
    let app2 = app.clone();
    let label = if preview { "Anteprima assemblaggio".to_string() } else { format!("Assemblaggio \"{}\"", options.name) };
    spawn_job(&app, &state, if preview { "stitch-preview" } else { "stitch" }, label, move |progress, cancel| {
        let s = app2.state::<AppState>();
        let metas = metas_for(&files)?;
        let mut opts = options.clone();
        if preview {
            opts.output_width = 2048;
            opts.force = true;
        }
        let quality = s.settings.lock().jpeg_quality;
        let out = stitch::stitch(&metas, &opts, &|p| imageio::decode_file(p), &|p, st| progress(p * if preview { 1.0 } else { 0.95 }, st), cancel)?;
        let Some(img) = out.image else {
            return Ok(json!({ "report": out.report, "project": null, "preview": null }));
        };
        if preview {
            let name = format!("preview_{}.jpg", uuid::Uuid::new_v4().simple());
            std::fs::write(s.cache.join(&name), imageio::encode_jpeg(&img, 85, &[])?)?;
            return Ok(json!({ "report": out.report, "project": null, "preview": name }));
        }
        progress(0.96, "salvataggio");
        let p = s.lib.add_stitched(&img, &opts.name, &out.report, &metas, quality)?;
        Ok(json!({ "report": out.report, "project": p, "preview": null }))
    })
}

// ----------------------------------------------------------------------------- libreria

#[tauri::command]
pub fn library_list(state: State<AppState>, query: LibraryQuery) -> Res<Vec<Project>> {
    state.lib.list(&query).map_err(e2s)
}
#[tauri::command]
pub fn library_get(state: State<AppState>, id: String) -> Res<Project> {
    state.lib.get(&id).map_err(e2s)
}
#[tauri::command]
pub fn library_rename(state: State<AppState>, id: String, name: String) -> Res<Project> {
    state.lib.rename(&id, &name).map_err(e2s)
}
#[tauri::command]
pub fn library_delete(state: State<AppState>, id: String) -> Res<()> {
    state.lib.delete(&id).map_err(e2s)
}
#[tauri::command]
pub fn library_move(state: State<AppState>, ids: Vec<String>, folder: Option<i64>) -> Res<()> {
    state.lib.move_to_folder(&ids, folder).map_err(e2s)
}
#[tauri::command]
pub fn folder_list(state: State<AppState>) -> Res<Vec<Folder>> {
    state.lib.folders().map_err(e2s)
}
#[tauri::command]
pub fn folder_create(state: State<AppState>, name: String) -> Res<Folder> {
    state.lib.folder_create(&name).map_err(e2s)
}
#[tauri::command]
pub fn folder_rename(state: State<AppState>, id: i64, name: String) -> Res<()> {
    state.lib.folder_rename(id, &name).map_err(e2s)
}
#[tauri::command]
pub fn folder_delete(state: State<AppState>, id: i64) -> Res<()> {
    state.lib.folder_delete(id).map_err(e2s)
}
#[tauri::command]
pub fn library_update_view(state: State<AppState>, id: String, edits: Edits, view: InitialView) -> Res<Project> {
    state.lib.update_view(&id, edits, view).map_err(e2s)
}
#[tauri::command]
pub fn library_master_path(state: State<AppState>, id: String) -> Res<String> {
    let p = state.lib.get(&id).map_err(e2s)?;
    Ok(state.lib.file_path(&p, &p.master_file).to_string_lossy().into_owned())
}

// ----------------------------------------------------------------------------- esportazione

#[tauri::command]
pub fn export_start(app: AppHandle, state: State<AppState>, options: ExportOptions) -> Res<String> {
    if options.project_ids.is_empty() {
        return Err("Nessun panorama selezionato".into());
    }
    let projects: Vec<Project> = options.project_ids.iter().map(|id| state.lib.get(id)).collect::<Result<_>>().map_err(e2s)?;
    let label = format!("Esportazione {}", options.format.to_uppercase());
    let app2 = app.clone();
    Ok(spawn_job(&app, &state, "export", label, move |progress, cancel| {
        let s = app2.state::<AppState>();
        let lib = &s.lib;
        let res = match options.format.as_str() {
            "jpg" | "tiff" | "png" => ExportResult { outputs: vec![export::export_image(lib, &projects[0], &options, progress)?.to_string_lossy().into()], warnings: vec![] },
            "html" => ExportResult { outputs: export::export_html(lib, &projects[0], &options, progress)?.iter().map(|p| p.to_string_lossy().into_owned()).collect(), warnings: vec![] },
            "mp4" => {
                let (p, w) = export::export_mp4(lib, &projects, &options, progress, cancel)?;
                ExportResult { outputs: vec![p.to_string_lossy().into()], warnings: w }
            }
            f => return Err(anyhow!("Formato non supportato: {f}")),
        };
        Ok(serde_json::to_value(res)?)
    }))
}

// ----------------------------------------------------------------------------- protocollo dss://

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("tif") | Some("tiff") => "image/tiff",
        _ => "application/octet-stream",
    }
}

/// Risolve dss://localhost/library/<id>/<file> e dss://localhost/cache/<file> entro le cartelle consentite.
pub fn resolve_dss(state: &AppState, url_path: &str) -> Option<PathBuf> {
    let decoded = percent_encoding::percent_decode_str(url_path).decode_utf8().ok()?;
    let parts: Vec<&str> = decoded.trim_start_matches('/').split('/').collect();
    let safe = |s: &str| !s.is_empty() && !s.contains("..") && !s.contains('\\') && !s.contains(':');
    let p = match parts.as_slice() {
        ["library", id, file] if safe(id) && safe(file) => state.lib.root.join(id).join(file),
        ["cache", file] if safe(file) => state.cache.join(file),
        _ => return None,
    };
    if p.is_file() { Some(p) } else { None }
}

pub fn handle_dss(app: &AppHandle, req: tauri::http::Request<Vec<u8>>, responder: tauri::UriSchemeResponder) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let path = req.uri().path().to_string();
        let resp = match resolve_dss(&state, &path).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b))) {
            Some((p, body)) => tauri::http::Response::builder()
                .status(200)
                .header("Content-Type", mime(&p))
                .header("Access-Control-Allow-Origin", "*")
                .header("Cache-Control", "no-cache")
                .body(body)
                .unwrap(),
            None => tauri::http::Response::builder().status(404).header("Access-Control-Allow-Origin", "*").body(Vec::new()).unwrap(),
        };
        responder.respond(resp);
    });
}

pub fn load_settings(path: &Path) -> Settings {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

// ----------------------------------------------------------------------------- disinstallazione

#[tauri::command]
pub fn uninstall_plan(app: AppHandle, state: State<AppState>) -> crate::uninstall::UninstallPlan {
    crate::uninstall::plan(&app, &state.lib.root)
}

#[tauri::command]
pub fn uninstall_run(app: AppHandle, state: State<AppState>, remove_library: bool) -> Res<()> {
    if !state.jobs.lock().is_empty() {
        return Err("Attendi la fine delle elaborazioni in corso prima di disinstallare.".into());
    }
    crate::uninstall::run(&app, &state.lib.root, remove_library).map_err(e2s)
}
