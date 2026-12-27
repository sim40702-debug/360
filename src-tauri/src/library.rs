//! Libreria locale dei panorami: database SQLite + cartella per progetto.
//!
//! Ogni progetto vive in `<libreria>/<id>/` con:
//! - `master.<ext>`   copia dell'originale importato (l'originale non viene mai toccato) o risultato dell'assemblaggio
//! - `display.jpg`    versione JPEG a piena risoluzione per il visualizzatore (solo se il master non è JPEG/PNG)
//! - `preview.jpg`    anteprima 2048 px per il caricamento progressivo
//! - `thumb.jpg`      miniatura per la griglia
use crate::gpano::{build_gpano_xmp, GPanoInput};
use crate::imageio::{self, Format};
use crate::jpegmeta;
use crate::types::*;
use anyhow::{anyhow, Context, Result};
use image::RgbImage;
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub struct Library {
    pub root: PathBuf,
    conn: Mutex<Connection>,
}

pub const PREVIEW_W: u32 = 2048;
pub const THUMB_W: u32 = 512;
/// Oltre questa larghezza il visualizzatore usa una copia ridotta (limite texture delle GPU).
pub const MAX_DISPLAY_W: u32 = 16384;

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

impl Library {
    pub fn open(root: &Path) -> Result<Library> {
        std::fs::create_dir_all(root)?;
        let conn = Connection::open(root.join("library.sqlite3"))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS projects (
               id TEXT PRIMARY KEY,
               name TEXT NOT NULL,
               kind TEXT NOT NULL,
               created_at TEXT NOT NULL,
               capture_date TEXT,
               width INTEGER NOT NULL,
               height INTEGER NOT NULL,
               file_size INTEGER NOT NULL,
               has_gps INTEGER NOT NULL,
               data TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_projects_created ON projects(created_at);
             CREATE TABLE IF NOT EXISTS folders (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT);
             INSERT OR IGNORE INTO meta(key, value) VALUES ('schema', '1');",
        )?;
        Ok(Library { root: root.to_path_buf(), conn: Mutex::new(conn) })
    }

    pub fn project_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn file_path(&self, p: &Project, file: &str) -> PathBuf {
        self.project_dir(&p.id).join(file)
    }

    pub fn save(&self, p: &Project) -> Result<()> {
        let data = serde_json::to_string(p)?;
        self.conn.lock().execute(
            "INSERT INTO projects(id,name,kind,created_at,capture_date,width,height,file_size,has_gps,data)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(id) DO UPDATE SET name=?2, kind=?3, capture_date=?5, width=?6, height=?7, file_size=?8, has_gps=?9, data=?10",
            params![p.id, p.name, p.kind, p.created_at, p.capture_date, p.width, p.height, p.file_size as i64, p.gps.is_some() as i32, data],
        )?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Project> {
        let data: String = self
            .conn
            .lock()
            .query_row("SELECT data FROM projects WHERE id=?1", [id], |r| r.get(0))
            .map_err(|_| anyhow!("Progetto non trovato"))?;
        Ok(serde_json::from_str(&data)?)
    }

    pub fn list(&self, q: &LibraryQuery) -> Result<Vec<Project>> {
        let mut sql = String::from("SELECT data FROM projects WHERE 1=1");
        let mut args: Vec<String> = Vec::new();
        if let Some(s) = q.search.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            sql.push_str(" AND (name LIKE ?1 ESCAPE '\\' OR data LIKE ?1 ESCAPE '\\')");
            args.push(format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")));
        }
        match q.kind.as_deref() {
            Some("imported") => sql.push_str(" AND kind='imported'"),
            Some("stitched") => sql.push_str(" AND kind='stitched'"),
            _ => {}
        }
        match q.gps.as_deref() {
            Some("with") => sql.push_str(" AND has_gps=1"),
            Some("without") => sql.push_str(" AND has_gps=0"),
            _ => {}
        }
        match q.folder {
            Some(0) => sql.push_str(" AND json_extract(data,'$.folderId') IS NULL"),
            Some(id) => sql.push_str(&format!(" AND json_extract(data,'$.folderId')={id}")),
            None => {}
        }
        sql.push_str(match q.sort.as_deref() {
            Some("date-asc") => " ORDER BY COALESCE(capture_date, created_at) ASC",
            Some("name") => " ORDER BY name COLLATE NOCASE ASC",
            Some("size") => " ORDER BY file_size DESC",
            Some("resolution") => " ORDER BY width*height DESC",
            Some("created") => " ORDER BY created_at DESC",
            _ => " ORDER BY COALESCE(capture_date, created_at) DESC",
        });
        let conn = self.conn.lock();
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params_from_iter(args.iter()), |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            if let Ok(p) = serde_json::from_str::<Project>(&r?) {
                out.push(p);
            }
        }
        Ok(out)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<Project> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("Il nome non può essere vuoto"));
        }
        let mut p = self.get(id)?;
        p.name = name.chars().take(200).collect();
        p.updated_at = now();
        self.save(&p)?;
        Ok(p)
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        let conn = self.conn.lock();
        let mut st = conn.prepare(
            "SELECT f.id, f.name, (SELECT COUNT(*) FROM projects p WHERE json_extract(p.data,'$.folderId')=f.id) FROM folders f",
        )?;
        let rows = st.query_map([], |r| Ok(Folder { id: r.get(0)?, name: r.get(1)?, count: r.get::<_, i64>(2)? as u64 }))?;
        let mut v = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        v.sort_by_key(|f| f.name.to_lowercase());
        Ok(v)
    }

    /// Nome ripulito, non vuoto e non già usato (senza distinguere maiuscole e minuscole).
    fn folder_name(&self, name: &str, except: Option<i64>) -> Result<String> {
        let name: String = name.trim().chars().take(100).collect();
        if name.is_empty() {
            return Err(anyhow!("Il nome della cartella non può essere vuoto"));
        }
        if self.folders()?.iter().any(|f| Some(f.id) != except && f.name.to_lowercase() == name.to_lowercase()) {
            return Err(anyhow!("Esiste già una cartella “{name}”"));
        }
        Ok(name)
    }

    pub fn folder_create(&self, name: &str) -> Result<Folder> {
        let name = self.folder_name(name, None)?;
        let conn = self.conn.lock();
        conn.execute("INSERT INTO folders(name) VALUES (?1)", [&name])?;
        Ok(Folder { id: conn.last_insert_rowid(), name, count: 0 })
    }

    pub fn folder_rename(&self, id: i64, name: &str) -> Result<()> {
        let name = self.folder_name(name, Some(id))?;
        if self.conn.lock().execute("UPDATE folders SET name=?1 WHERE id=?2", params![name, id])? == 0 {
            return Err(anyhow!("Cartella non trovata"));
        }
        Ok(())
    }

    /// Elimina solo la cartella: i panorami che contiene restano nella libreria, senza cartella.
    pub fn folder_delete(&self, id: i64) -> Result<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute("UPDATE projects SET data=json_remove(data,'$.folderId') WHERE json_extract(data,'$.folderId')=?1", [id])?;
        tx.execute("DELETE FROM folders WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// Mette i panorami in una cartella, oppure fuori da ogni cartella (`None`).
    pub fn move_to_folder(&self, ids: &[String], folder: Option<i64>) -> Result<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        if let Some(f) = folder {
            let n: i64 = tx.query_row("SELECT COUNT(*) FROM folders WHERE id=?1", [f], |r| r.get(0))?;
            if n == 0 {
                return Err(anyhow!("Cartella non trovata"));
            }
        }
        for id in ids {
            tx.execute("UPDATE projects SET data=json_set(data,'$.folderId',?1) WHERE id=?2", params![folder, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_view(&self, id: &str, edits: Edits, view: InitialView) -> Result<Project> {
        let mut p = self.get(id)?;
        p.edits = edits;
        p.view = view;
        p.updated_at = now();
        self.save(&p)?;
        Ok(p)
    }

    /// Elimina il progetto: la cartella va nel Cestino del sistema (recuperabile).
    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.project_dir(id);
        if dir.exists() {
            if let Err(e) = trash::delete(&dir) {
                log::warn(&format!("cestino non disponibile ({e}), elimino la cartella"));
                std::fs::remove_dir_all(&dir)?;
            }
        }
        self.conn.lock().execute("DELETE FROM projects WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn count(&self) -> Result<u64> {
        Ok(self.conn.lock().query_row("SELECT COUNT(*) FROM projects", [], |r| r.get::<_, i64>(0))? as u64)
    }

    fn new_dir(&self) -> Result<(String, PathBuf)> {
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        let dir = self.project_dir(&id);
        std::fs::create_dir_all(&dir)?;
        Ok((id, dir))
    }

    /// Crea anteprima e miniatura per un'immagine (equirettangolare o ritagliata).
    fn write_derivatives(dir: &Path, img: &RgbImage) -> Result<()> {
        let pw = PREVIEW_W.min(img.width());
        let ph = ((img.height() as f64 * pw as f64 / img.width() as f64).round() as u32).max(1);
        let preview = imageio::resize(img, pw, ph);
        std::fs::write(dir.join("preview.jpg"), imageio::encode_jpeg(&preview, 85, &[])?)?;
        let tw = THUMB_W.min(pw);
        let th = ((ph as f64 * tw as f64 / pw as f64).round() as u32).max(1);
        let thumb = imageio::resize(&preview, tw, th);
        std::fs::write(dir.join("thumb.jpg"), imageio::encode_jpeg(&thumb, 82, &[])?)?;
        Ok(())
    }

    /// Importa un panorama già assemblato (copia; l'originale resta invariato).
    pub fn import_panorama(&self, meta: &ImageMeta, force_partial: bool) -> Result<Project> {
        let src = Path::new(&meta.path);
        let fmt = imageio::sniff_file(src);
        if fmt == Format::Unknown {
            return Err(anyhow!("Formato non supportato: {}", meta.name));
        }
        let img = imageio::decode_file(src)?;
        let (w, h) = img.dimensions();
        let crop = match meta.gpano.as_ref().and_then(|g| g.crop) {
            Some(c) => c,
            None if (w as f64 / h as f64 - 2.0).abs() < 0.02 => PanoCrop::full(w, h),
            None if force_partial || w as f64 / h as f64 > 2.0 => {
                // panorama parziale senza GPano: 360° in orizzontale, centrato verticalmente
                let full_h = w / 2;
                PanoCrop { full_w: w, full_h, crop_w: w, crop_h: h.min(full_h), left: 0, top: full_h.saturating_sub(h) / 2 }
            }
            None => return Err(anyhow!("{} non è un panorama equirettangolare (proporzioni {}x{}).", meta.name, w, h)),
        };
        let (id, dir) = self.new_dir()?;
        let res = (|| -> Result<Project> {
            let master = format!("master.{}", fmt.ext());
            std::fs::copy(src, dir.join(&master)).context("copia dell'originale")?;
            let display = if fmt == Format::Jpeg && w <= MAX_DISPLAY_W {
                master.clone()
            } else {
                let d = if w > MAX_DISPLAY_W {
                    imageio::resize(&img, MAX_DISPLAY_W, (h as f64 * MAX_DISPLAY_W as f64 / w as f64).round() as u32)
                } else {
                    img.clone()
                };
                std::fs::write(dir.join("display.jpg"), imageio::encode_jpeg(&d, 92, &[])?)?;
                "display.jpg".into()
            };
            Self::write_derivatives(&dir, &img)?;
            let name = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Panorama".into());
            let p = Project {
                id: id.clone(),
                name,
                kind: "imported".into(),
                created_at: now(),
                updated_at: now(),
                capture_date: meta.capture_date.clone(),
                master_file: master,
                master_format: fmt.as_str().into(),
                display_file: display,
                preview_file: "preview.jpg".into(),
                thumb_file: "thumb.jpg".into(),
                width: w,
                height: h,
                file_size: meta.size,
                crop,
                gps: meta.gps,
                camera_model: meta.model.clone(),
                source_path: Some(meta.path.clone()),
                sources: vec![],
                edits: Edits::default(),
                view: InitialView::default(),
                stitch_report: None,
                heading: meta.gpano.as_ref().and_then(|g| g.heading).unwrap_or(0.0),
                folder_id: None,
            };
            self.save(&p)?;
            Ok(p)
        })();
        if res.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        res
    }

    /// Salva un panorama assemblato come nuovo progetto (JPEG con EXIF del primo scatto e GPano).
    pub fn add_stitched(&self, img: &RgbImage, name: &str, report: &StitchReport, shots: &[ImageMeta], quality: u8) -> Result<Project> {
        let (w, h) = img.dimensions();
        let (id, dir) = self.new_dir()?;
        let res = (|| -> Result<Project> {
            let crop = PanoCrop::full(w, h);
            let first = shots.first();
            let exif = first
                .and_then(|m| std::fs::read(&m.path).ok())
                .and_then(|b| jpegmeta::get_exif(&b))
                .map(|e| jpegmeta::sanitize_exif(&e, w, h))
                .unwrap_or_else(|| {
                    jpegmeta::build_exif(&jpegmeta::ExifInput {
                        make: first.and_then(|m| m.make.clone()),
                        model: first.and_then(|m| m.model.clone()),
                        software: Some("Sphere Studio".into()),
                        width: Some(w),
                        height: Some(h),
                        gps: first.and_then(|m| m.gps).map(|g| (g.lat, g.lon, g.alt)),
                        ..Default::default()
                    })
                });
            let xmp = build_gpano_xmp(&GPanoInput {
                crop,
                heading: 0.0,
                initial_view: None,
                source_count: Some(shots.len() as u32),
                first_photo_date: first.and_then(|m| m.capture_date.clone()),
            });
            let jpg = imageio::encode_jpeg(img, quality, &[exif, jpegmeta::xmp_segment(&xmp)])?;
            std::fs::write(dir.join("master.jpg"), &jpg)?;
            Self::write_derivatives(&dir, img)?;
            // vista iniziale: direzione del primo scatto all'orizzonte
            let start_yaw = shots.iter().find_map(|m| m.gimbal.filter(|g| g.pitch.abs() < 20.0).map(|g| g.yaw)).unwrap_or(0.0);
            let p = Project {
                id: id.clone(),
                name: if name.trim().is_empty() { "Panorama Sphere".into() } else { name.trim().into() },
                kind: "stitched".into(),
                created_at: now(),
                updated_at: now(),
                capture_date: first.and_then(|m| m.capture_date.clone()),
                master_file: "master.jpg".into(),
                master_format: "jpeg".into(),
                display_file: if w <= MAX_DISPLAY_W { "master.jpg".into() } else { "display.jpg".into() },
                preview_file: "preview.jpg".into(),
                thumb_file: "thumb.jpg".into(),
                width: w,
                height: h,
                file_size: jpg.len() as u64,
                crop,
                gps: first.and_then(|m| m.gps),
                camera_model: first.and_then(|m| m.model.clone()),
                source_path: shots.first().and_then(|m| Path::new(&m.path).parent().map(|p| p.to_string_lossy().into_owned())),
                sources: shots.iter().map(|m| m.path.clone()).collect(),
                edits: Edits::default(),
                view: InitialView { yaw: (start_yaw + 540.0).rem_euclid(360.0) - 180.0, pitch: 0.0, fov: 90.0 },
                stitch_report: Some(report.clone()),
                heading: 0.0,
                folder_id: None,
            };
            if w > MAX_DISPLAY_W {
                let d = imageio::resize(img, MAX_DISPLAY_W, MAX_DISPLAY_W / 2);
                std::fs::write(dir.join("display.jpg"), imageio::encode_jpeg(&d, 92, &[])?)?;
            }
            self.save(&p)?;
            Ok(p)
        })();
        if res.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        res
    }

    /// Carica l'immagine master del progetto (pixel a piena risoluzione).
    pub fn load_master(&self, p: &Project) -> Result<RgbImage> {
        imageio::decode_file(&self.file_path(p, &p.master_file))
    }
}

pub mod log {
    pub fn warn(msg: &str) {
        eprintln!("[Sphere Studio] {msg}");
    }
}
