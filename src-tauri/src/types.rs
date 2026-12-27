//! Strutture dati condivise con l'interfaccia (serializzate in camelCase).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gps {
    pub lat: f64,
    pub lon: f64,
    pub alt: Option<f64>,
}

/// Area visibile del panorama (standard GPano, gestione dei panorami ritagliati).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PanoCrop {
    pub full_w: u32,
    pub full_h: u32,
    pub crop_w: u32,
    pub crop_h: u32,
    pub left: u32,
    pub top: u32,
}
impl PanoCrop {
    pub fn full(w: u32, h: u32) -> Self {
        PanoCrop { full_w: w, full_h: h, crop_w: w, crop_h: h, left: 0, top: 0 }
    }
    pub fn is_full(&self) -> bool {
        self.crop_w == self.full_w && self.crop_h == self.full_h
    }
    /// Ridimensiona il crop in proporzione a una nuova larghezza dell'immagine ritagliata.
    pub fn scaled_to(&self, new_crop_w: u32, new_crop_h: u32) -> Self {
        let s = new_crop_w as f64 / self.crop_w as f64;
        PanoCrop {
            full_w: (self.full_w as f64 * s).round() as u32,
            full_h: (self.full_h as f64 * s).round() as u32,
            crop_w: new_crop_w,
            crop_h: new_crop_h,
            left: (self.left as f64 * s).round() as u32,
            top: (self.top as f64 * s).round() as u32,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ypr {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    Equirect,
    SphereSource,
    Photo,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GPanoMeta {
    pub projection: Option<String>,
    pub heading: Option<f64>,
    pub crop: Option<PanoCrop>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageMeta {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub mtime_ms: f64,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub make: Option<String>,
    pub model: Option<String>,
    pub capture_date: Option<String>,
    pub focal_length: Option<f64>,
    pub focal_length35: Option<f64>,
    pub gps: Option<Gps>,
    pub gimbal: Option<Ypr>,
    pub flight: Option<Ypr>,
    pub gpano: Option<GPanoMeta>,
    pub kind: FileKind,
    pub kind_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub yaw: f64,
    pub pitch: f64,
    pub area_deg2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CoverageReport {
    pub covered: f64,
    pub gaps: Vec<Gap>,
    pub small_holes: u32,
    pub sky_fill_from: Option<f64>,
    pub nadir_fill: bool,
    pub complete: bool,
    pub missing_metadata: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowInfo {
    pub pitch: f64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Footprint {
    pub file: String,
    /// poligono del bordo in gradi (lon, lat)
    pub outline: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SphereGroup {
    pub id: String,
    pub folder: String,
    pub files: Vec<ImageMeta>,
    pub capture_date: Option<String>,
    pub model: Option<String>,
    pub rows: Vec<RowInfo>,
    pub coverage: CoverageReport,
    pub footprints: Vec<Footprint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanError {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub panoramas: Vec<ImageMeta>,
    pub groups: Vec<SphereGroup>,
    pub others: Vec<ImageMeta>,
    pub errors: Vec<ScanError>,
    pub scanned: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Edits {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub exposure: f64,
    pub contrast: f64,
    pub saturation: f64,
}
impl Default for Edits {
    fn default() -> Self {
        Edits { yaw: 0.0, pitch: 0.0, roll: 0.0, exposure: 0.0, contrast: 0.0, saturation: 0.0 }
    }
}
impl Edits {
    pub fn is_identity(&self) -> bool {
        *self == Edits::default()
    }
    pub fn has_rotation(&self) -> bool {
        self.yaw != 0.0 || self.pitch != 0.0 || self.roll != 0.0
    }
    pub fn has_color(&self) -> bool {
        self.exposure != 0.0 || self.contrast != 0.0 || self.saturation != 0.0
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InitialView {
    pub yaw: f64,
    pub pitch: f64,
    pub fov: f64,
}
impl Default for InitialView {
    fn default() -> Self {
        InitialView { yaw: 0.0, pitch: 0.0, fov: 90.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StitchOptions {
    pub name: String,
    pub output_width: u32,
    pub refine: bool,
    pub exposure_compensation: bool,
    pub fill_sky: bool,
    pub blend_sharpness: f64,
    pub force: bool,
    pub focal35_override: Option<f64>,
}
impl Default for StitchOptions {
    fn default() -> Self {
        StitchOptions {
            name: "Panorama".into(),
            output_width: 8192,
            refine: true,
            exposure_compensation: true,
            fill_sky: true,
            blend_sharpness: 3.0,
            force: false,
            focal35_override: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Alignment {
    pub mean_score: f64,
    pub min_score: f64,
    pub scored_images: u32,
    pub max_adjust_deg: f64,
    pub mean_adjust_deg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PoseOut {
    pub file: String,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub score: Option<f64>,
    pub gain: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StitchReport {
    pub ok: bool,
    pub status: String, // success | warning | failed
    pub images: u32,
    pub width: u32,
    pub height: u32,
    pub alignment: Alignment,
    pub coverage: CoverageReport,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub duration_ms: u64,
    pub poses: Vec<PoseOut>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub kind: String, // imported | stitched
    pub created_at: String,
    pub updated_at: String,
    pub capture_date: Option<String>,
    pub master_file: String,
    pub master_format: String,
    pub display_file: String,
    pub preview_file: String,
    pub thumb_file: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub crop: PanoCrop,
    pub gps: Option<Gps>,
    pub camera_model: Option<String>,
    pub source_path: Option<String>,
    pub sources: Vec<String>,
    pub edits: Edits,
    pub view: InitialView,
    pub stitch_report: Option<StitchReport>,
    pub heading: f64,
    /// cartella della libreria (assente nei progetti creati fino alla 0.1.1)
    #[serde(default)]
    pub folder_id: Option<i64>,
}

/// Cartella della libreria: solo un raggruppamento, i file dei panorami non si spostano su disco.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryQuery {
    pub search: Option<String>,
    pub kind: Option<String>,
    pub gps: Option<String>,
    pub sort: Option<String>,
    /// id della cartella; 0 = panorami senza cartella; assente = tutti
    pub folder: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: String, // jpg | tiff | png | mp4 | html
    pub project_ids: Vec<String>,
    pub destination: String,
    pub apply_edits: bool,
    pub width: Option<u32>,
    pub jpeg_quality: Option<u8>,
    pub tiff_compression: Option<String>,
    pub pad_to_full: Option<bool>,
    pub preserve_exif: Option<bool>,
    pub codec: Option<String>,
    pub fps: Option<u32>,
    pub seconds_per_pano: Option<f64>,
    pub rotation_deg_per_sec: Option<f64>,
    pub crossfade: Option<f64>,
    pub zip: Option<bool>,
    pub html_max_width: Option<u32>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub outputs: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub stitch_width: u32,
    pub blend_sharpness: f64,
    pub jpeg_quality: u8,
    pub viewer_sensitivity: f64,
    pub invert_drag: bool,
    pub auto_rotate_speed: f64,
    pub max_threads: u32,
    pub onboarding_done: bool,
    /// verifica la presenza di una nuova versione su GitHub all'avvio (disattivata di base: nessuna connessione non richiesta)
    pub check_updates_on_start: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "it".into(),
            stitch_width: 8192,
            blend_sharpness: 3.0,
            jpeg_quality: 92,
            viewer_sensitivity: 1.0,
            invert_drag: false,
            auto_rotate_speed: 6.0,
            max_threads: 0,
            onboarding_done: false,
            check_updates_on_start: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEvent {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub progress: f64,
    pub stage: String,
    pub state: String, // running | done | error | cancelled
    pub error: Option<String>,
    pub result: Option<serde_json::Value>,
}
