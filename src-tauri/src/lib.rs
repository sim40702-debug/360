//! Sphere Studio — backend Rust (Tauri 2).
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
use tauri::Manager;

/// Percorsi passati da riga di comando o dall'associazione file (doppio clic su un JPG).
fn cli_paths() -> Vec<String> {
    std::env::args().skip(1).filter(|a| !a.starts_with('-') && std::path::Path::new(a).exists()).collect()
}

/// Fino alla 0.1.0 l'app aveva un altro identificativo: la libreria esistente viene spostata
/// nella nuova cartella. Non sovrascrive mai dati già presenti.
fn migrate_old_data(data: &std::path::Path) {
    let old = data.with_file_name("app.djispherestudio.desktop");
    if data.exists() || !old.join("library").exists() {
        return;
    }
    if let Err(e) = std::fs::rename(&old, data) {
        eprintln!("[Sphere Studio] impossibile spostare i dati della versione precedente: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sposta_la_libreria_precedente_senza_sovrascrivere() {
        let d = tempfile::tempdir().unwrap();
        let (old, new) = (d.path().join("app.djispherestudio.desktop"), d.path().join("app.spherestudio.desktop"));
        std::fs::create_dir_all(old.join("library")).unwrap();
        std::fs::write(old.join("library/x"), "1").unwrap();
        super::migrate_old_data(&new);
        assert!(new.join("library/x").exists() && !old.exists());
        std::fs::create_dir_all(old.join("library")).unwrap();
        super::migrate_old_data(&new);
        assert!(new.join("library/x").exists() && old.exists());
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_notification::init())
        .register_asynchronous_uri_scheme_protocol("dss", |ctx, req, responder| app::handle_dss(ctx.app_handle(), req, responder))
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let cfg = app.path().app_config_dir()?;
            let cache = app.path().app_cache_dir()?.join("thumbs");
            migrate_old_data(&data);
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
            app::library_move,
            app::folder_list,
            app::folder_create,
            app::folder_rename,
            app::folder_delete,
            app::library_master_path,
            app::export_start,
            app::job_cancel,
            app::uninstall_plan,
            app::uninstall_run,
        ])
        .build(tauri::generate_context!())
        .expect("errore durante l'avvio di Sphere Studio");

    app.run(|handle, event| {
        // macOS: file aperti dal Finder ("Apri con…")
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            let paths: Vec<String> = urls.iter().filter_map(|u| u.to_file_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect();
            if let Some(s) = handle.try_state::<AppState>() {
                s.pending_open.lock().extend(paths.clone());
            }
            let _ = tauri::Emitter::emit(handle, "open-files", paths);
        }
        let _ = (handle, &event);
    });
}
