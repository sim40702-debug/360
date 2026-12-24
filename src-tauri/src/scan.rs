//! Scansione di file e cartelle, riconoscimento dei panorami e raggruppamento dei set DJI Sphere.
use crate::metadata::{is_supported, read_meta};
use crate::stitch;
use crate::types::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MAX_FILES: usize = 20000;
/// Pausa massima tra due scatti consecutivi dello stesso set.
pub const GROUP_GAP_SECONDS: i64 = 30;

pub fn collect_files(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in inputs {
        if p.is_dir() {
            for e in walkdir::WalkDir::new(p).max_depth(6).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                let name = e.file_name().to_string_lossy();
                if e.file_type().is_file() && !name.starts_with('.') && is_supported(e.path()) {
                    out.push(e.path().to_path_buf());
                }
                if out.len() >= MAX_FILES {
                    break;
                }
            }
        } else if p.is_file() {
            out.push(p.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn scan(inputs: &[PathBuf], progress: &(dyn Fn(f64) + Sync)) -> ScanResult {
    let files = collect_files(inputs);
    let n = files.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let metas: Vec<Result<ImageMeta, ScanError>> = files
        .par_iter()
        .map(|p| {
            let r = read_meta(p).map_err(|e| ScanError { path: p.to_string_lossy().into(), message: e.to_string() });
            let d = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if d % 8 == 0 || d == n {
                progress(d as f64 / n.max(1) as f64);
            }
            r
        })
        .collect();
    let mut res = ScanResult { scanned: n as u32, ..Default::default() };
    let mut sources = Vec::new();
    for m in metas {
        match m {
            Ok(m) => match m.kind {
                FileKind::Equirect => res.panoramas.push(m),
                FileKind::SphereSource => sources.push(m),
                FileKind::Unsupported => res.errors.push(ScanError { path: m.path.clone(), message: format!("File non leggibile: {}", m.kind_reason) }),
                FileKind::Photo => res.others.push(m),
            },
            Err(e) => res.errors.push(e),
        }
    }
    let (groups, leftovers) = group_sources(sources);
    res.groups = groups;
    res.others.extend(leftovers);
    res
}

fn ts(m: &ImageMeta) -> Option<i64> {
    m.capture_date.as_deref().and_then(|d| chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%dT%H:%M:%S").ok()).map(|d| d.and_utc().timestamp())
}

/// Raggruppa gli scatti: stessa cartella, stessa camera, scatti consecutivi senza pause lunghe.
pub fn group_sources(mut sources: Vec<ImageMeta>) -> (Vec<SphereGroup>, Vec<ImageMeta>) {
    let mut by_folder: BTreeMap<(String, String), Vec<ImageMeta>> = BTreeMap::new();
    for m in sources.drain(..) {
        let folder = Path::new(&m.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        by_folder.entry((folder, m.model.clone().unwrap_or_default())).or_default().push(m);
    }
    let mut groups = Vec::new();
    let mut leftovers = Vec::new();
    for ((folder, model), mut list) in by_folder {
        list.sort_by(|a, b| ts(a).cmp(&ts(b)).then_with(|| a.name.cmp(&b.name)));
        let mut cur: Vec<ImageMeta> = Vec::new();
        let mut flush = |cur: &mut Vec<ImageMeta>| {
            if cur.len() >= 3 {
                groups.push(make_group(&folder, &model, std::mem::take(cur)));
            } else {
                leftovers.append(cur);
            }
        };
        for m in list {
            if let (Some(last), Some(t)) = (cur.last().and_then(ts), ts(&m)) {
                if t - last > GROUP_GAP_SECONDS || t < last {
                    flush(&mut cur);
                }
            }
            cur.push(m);
        }
        flush(&mut cur);
    }
    groups.sort_by(|a, b| a.capture_date.cmp(&b.capture_date));
    (groups, leftovers)
}

pub fn make_group(folder: &str, model: &str, files: Vec<ImageMeta>) -> SphereGroup {
    let opts = StitchOptions::default();
    let coverage = stitch::check_set(&files, &opts);
    let footprints = stitch::footprints(&files, &opts);
    let mut rows: Vec<RowInfo> = Vec::new();
    for m in &files {
        if let Some(g) = m.gimbal {
            if let Some(r) = rows.iter_mut().find(|r| (r.pitch - g.pitch).abs() < 8.0) {
                r.count += 1;
            } else {
                rows.push(RowInfo { pitch: g.pitch.round(), count: 1 });
            }
        }
    }
    rows.sort_by(|a, b| b.pitch.partial_cmp(&a.pitch).unwrap());
    let id = format!("{:x}", {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for f in &files {
            f.path.hash(&mut h);
        }
        h.finish()
    });
    SphereGroup {
        id,
        folder: folder.to_string(),
        capture_date: files.first().and_then(|f| f.capture_date.clone()),
        model: if model.is_empty() { None } else { Some(model.to_string()) },
        rows,
        coverage,
        footprints,
        files,
    }
}
