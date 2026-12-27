//! Disinstallazione completa dall'interno dell'app.
//!
//! - Windows (installer NSIS): rimuove i dati scelti e avvia `uninstall.exe` in modalità silenziosa.
//! - Windows (portabile): rimuove i dati e apre la cartella dell'app, da eliminare a mano.
//! - Windows (versione portabile): rimuove i dati e fa eliminare l'eseguibile dopo la chiusura.
//! - Linux (AppImage): rimuove i dati e sposta il file AppImage nel Cestino.
//! - macOS: rimuove dati, cache, preferenze e stato salvato, sposta l'app nel Cestino.
//!
//! La libreria dei panorami (se scelta) va nel Cestino/Cestino di Windows: resta recuperabile.
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallPlan {
    pub supported: bool,
    pub reason: Option<String>,
    pub method: String,
    pub app_path: Option<String>,
    pub library_path: String,
    pub data_paths: Vec<String>,
}

fn identifier(app: &AppHandle) -> String {
    app.config().identifier.clone()
}

/// Eseguibile in esecuzione da una cartella di build (sviluppo): la disinstallazione non ha senso.
fn is_dev_build() -> bool {
    std::env::current_exe()
        .map(|p| {
            let s = p.to_string_lossy().replace('\\', "/");
            s.contains("/target/debug/") || s.contains("/target/release/") || s.contains("/target/x86_64") || s.contains("/target/aarch64")
        })
        .unwrap_or(true)
}

/// Cartelle di dati dell'app (escluso il bundle e la libreria).
fn data_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let p = app.path();
    let mut v: Vec<PathBuf> = [p.app_config_dir(), p.app_cache_dir(), p.app_local_data_dir(), p.app_log_dir()].into_iter().flatten().collect();
    let id = identifier(app);
    #[cfg(target_os = "macos")]
    if let Ok(home) = p.home_dir() {
        let lib = home.join("Library");
        v.push(lib.join("WebKit").join(&id));
        v.push(lib.join("Caches").join(&id));
        v.push(lib.join("HTTPStorages").join(&id));
        v.push(lib.join("Saved Application State").join(format!("{id}.savedState")));
        v.push(lib.join("Preferences").join(format!("{id}.plist")));
    }
    #[cfg(windows)]
    if let Ok(local) = p.local_data_dir() {
        v.push(local.join(&id)); // dati WebView2 (EBWebView)
    }
    let _ = id;
    v.sort();
    v.dedup();
    v
}

/// Bundle .app (macOS) o cartella di installazione (Windows).
fn install_location() -> Option<PathBuf> {
    // Linux: il file AppImage, non la cartella temporanea in cui viene montato
    #[cfg(target_os = "linux")]
    if let Some(f) = std::env::var_os("APPIMAGE") {
        return Some(PathBuf::from(f));
    }
    let exe = std::env::current_exe().ok()?;
    #[cfg(target_os = "macos")]
    {
        return exe.ancestors().find(|a| a.extension().map(|e| e == "app").unwrap_or(false)).map(|p| p.to_path_buf());
    }
    #[cfg(not(target_os = "macos"))]
    {
        exe.parent().map(|p| p.to_path_buf())
    }
}

pub fn plan(app: &AppHandle, library: &Path) -> UninstallPlan {
    let data_paths = data_dirs(app).into_iter().filter(|p| p.exists() && !library.starts_with(p)).map(|p| p.to_string_lossy().into_owned()).collect();
    let loc = install_location();
    let (supported, reason, method) = if is_dev_build() {
        (false, Some("Versione di sviluppo: la disinstallazione è disponibile solo nell'app installata.".to_string()), "none".to_string())
    } else if cfg!(target_os = "macos") {
        match &loc {
            Some(_) => (true, None, "mac-trash".into()),
            None => (false, Some("Bundle dell'applicazione non trovato.".into()), "none".into()),
        }
    } else if cfg!(windows) {
        match loc.as_ref().map(|d| d.join("uninstall.exe")).filter(|u| u.is_file()) {
            Some(_) => (true, None, "nsis".into()),
            None => (true, None, "portable".into()),
        }
    } else if std::env::var_os("APPIMAGE").is_some() {
        (true, None, "appimage".into())
    } else {
        (false, Some("Piattaforma non supportata.".into()), "none".into())
    };
    UninstallPlan { supported, reason, method, app_path: loc.map(|p| p.to_string_lossy().into_owned()), library_path: library.to_string_lossy().into_owned(), data_paths }
}

fn remove_path(p: &Path) {
    if !p.exists() {
        return;
    }
    let r = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    if let Err(e) = r {
        eprintln!("[uninstall] impossibile rimuovere {}: {e}", p.display());
    }
}

/// Esegue la disinstallazione. In caso di successo l'app termina.
pub fn run(app: &AppHandle, library: &Path, remove_library: bool) -> Result<()> {
    let pl = plan(app, library);
    if !pl.supported {
        return Err(anyhow!(pl.reason.unwrap_or_default()));
    }
    // 1. libreria nel Cestino (recuperabile)
    if remove_library && library.exists() {
        trash::delete(library).map_err(|e| anyhow!("Impossibile spostare la libreria nel Cestino: {e}"))?;
    }
    // 2. dati, cache, preferenze (la libreria, se conservata, sta in app_data_dir e non viene toccata)
    let data_dir = app.path().app_data_dir().ok();
    for p in data_dirs(app) {
        if library.starts_with(&p) {
            // cartella che contiene la libreria: rimuovi tutto il resto
            if !remove_library || library.exists() {
                if let Ok(rd) = std::fs::read_dir(&p) {
                    for e in rd.flatten() {
                        if !library.starts_with(e.path()) {
                            remove_path(&e.path());
                        }
                    }
                }
                continue;
            }
        }
        remove_path(&p);
    }
    if remove_library {
        if let Some(d) = data_dir {
            remove_path(&d);
        }
    }
    // 3. applicazione
    let loc = install_location().ok_or_else(|| anyhow!("percorso dell'app non trovato"))?;
    match pl.method.as_str() {
        "mac-trash" | "appimage" => {
            trash::delete(&loc).map_err(|e| anyhow!("Impossibile spostare l'app nel Cestino ({e}). Spostala a mano nel Cestino."))?;
        }
        "nsis" => {
            let un = loc.join("uninstall.exe");
            let mut c = std::process::Command::new(&un);
            c.arg("/S");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x0000_0008); // DETACHED_PROCESS
            }
            c.spawn().map_err(|e| anyhow!("Impossibile avviare il disinstallatore: {e}"))?;
        }
        "portable" => {
            // versione portabile: i dati sono già stati rimossi; l'eseguibile non si auto-elimina
            // (un processo che cancella sé stesso è un comportamento tipico dei malware e fa scattare
            // gli antivirus). Si apre la cartella in Esplora file perché l'utente la elimini.
            let exe = std::env::current_exe()?;
            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", exe.display())).spawn();
        }
        _ => return Err(anyhow!("metodo non supportato")),
    }
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        h.exit(0);
    });
    Ok(())
}
