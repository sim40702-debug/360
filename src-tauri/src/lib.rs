//! DJI Sphere Studio — backend Rust (Tauri 2).
pub mod app;
pub mod equirect;
pub mod export;
pub mod gpano;
pub mod imageio;
pub mod jpegmeta;
pub mod library;
pub mod metadata;
pub mod mp4meta;
pub mod scan;
pub mod stitch;
pub mod testdata;
pub mod types;
pub mod uninstall;

use app::AppState;
use tauri::{Emitter, Manager};

/// Percorsi passati da riga di comando o dall'associazione file (doppio clic su un JPG).
fn cli_paths() -> Vec<String> {
    std::env::args().skip(1).filter(|a| !a.starts_with('-') && std::path::Path::new(a).exists()).collect()
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .register_asynchronous_uri_scheme_protocol("dss", |ctx, req, responder| app::handle_dss(ctx.app_handle(), req, responder))
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let cfg = app.path().app_config_dir()?;
            let cache = app.path().app_cache_dir()?.join("thumbs");
            std::fs::create_dir_all(&cfg)?;
            std::fs::create_dir_all(&cache)?;
            let settings_path = cfg.join("settings.json");
            let settings = app::load_settings(&settings_path);
            if settings.max_threads > 0 {
                let _ = rayon::ThreadPoolBuilder::new().num_threads(settings.max_threads as usize).build_global();
            }
            let lib = library::Library::open(&data.join("library")).map_err(|e| e.to_string())?;
            app.manage(AppState {
                lib,
                cache,
                settings_path,
                settings: parking_lot::Mutex::new(settings),
                jobs: Default::default(),
                allowed: Default::default(),
                pending_open: parking_lot::Mutex::new(cli_paths()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app::app_info,
            app::get_settings,
            app::set_settings,
            app::take_pending_open,
            app::clear_cache,
            app::scan_start,
            app::thumbnail,
            app::import_start,
            app::stitch_check,
            app::stitch_start,
            app::library_list,
            app::library_get,
            app::library_rename,
            app::library_delete,
            app::library_update_view,
            app::library_master_path,
            app::export_start,
            app::job_cancel,
            app::uninstall_plan,
            app::uninstall_run,
        ])
        .build(tauri::generate_context!())
        .expect("errore durante l'avvio di DJI Sphere Studio");

    app.run(|handle, event| {
        // macOS: file aperti dal Finder ("Apri con…")
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            let paths: Vec<String> = urls.iter().filter_map(|u| u.to_file_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect();
            if let Some(s) = handle.try_state::<AppState>() {
                s.pending_open.lock().extend(paths.clone());
            }
            let _ = handle.emit("open-files", paths);
        }
        let _ = (handle, &event);
    });
}
