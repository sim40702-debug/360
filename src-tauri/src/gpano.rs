//! Metadati XMP GPano (Google Photo Sphere): generazione e lettura.
use crate::types::{InitialView, PanoCrop};
use regex::Regex;
use std::collections::HashMap;

pub struct GPanoInput {
    pub crop: PanoCrop,
    pub heading: f64,
    pub initial_view: Option<InitialView>,
    pub source_count: Option<u32>,
    pub first_photo_date: Option<String>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn build_gpano_xmp(g: &GPanoInput) -> String {
    let c = g.crop;
    let mut props: Vec<(&str, String)> = vec![
        ("GPano:UsePanoramaViewer", "True".into()),
        ("GPano:ProjectionType", "equirectangular".into()),
        ("GPano:FullPanoWidthPixels", c.full_w.to_string()),
        ("GPano:FullPanoHeightPixels", c.full_h.to_string()),
        ("GPano:CroppedAreaImageWidthPixels", c.crop_w.to_string()),
        ("GPano:CroppedAreaImageHeightPixels", c.crop_h.to_string()),
        ("GPano:CroppedAreaLeftPixels", c.left.to_string()),
        ("GPano:CroppedAreaTopPixels", c.top.to_string()),
        ("GPano:PoseHeadingDegrees", format!("{:.1}", g.heading.rem_euclid(360.0))),
        ("GPano:PosePitchDegrees", "0.0".into()),
        ("GPano:PoseRollDegrees", "0.0".into()),
    ];
    if let Some(v) = g.initial_view {
        // L'heading iniziale è espresso rispetto al nord: heading del centro + yaw della vista.
        props.push(("GPano:InitialViewHeadingDegrees", format!("{}", (g.heading + v.yaw).rem_euclid(360.0).round() as i64 % 360)));
        props.push(("GPano:InitialViewPitchDegrees", format!("{}", v.pitch.round() as i64)));
        props.push(("GPano:InitialViewRollDegrees", "0".into()));
        props.push(("GPano:InitialHorizontalFOVDegrees", format!("{:.1}", v.fov)));
    }
    if let Some(n) = g.source_count {
        props.push(("GPano:SourcePhotosCount", n.to_string()));
    }
    if let Some(d) = &g.first_photo_date {
        props.push(("GPano:FirstPhotoDate", esc(d)));
    }
    props.push(("GPano:StitchingSoftware", "DJI Sphere Studio".into()));
    let body: String = props.iter().map(|(k, v)| format!("   <{k}>{v}</{k}>\n")).collect();
    format!(
        "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"DJI Sphere Studio\">\n\
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
  <rdf:Description rdf:about=\"\"\n\
    xmlns:GPano=\"http://ns.google.com/photos/1.0/panorama/\"\n\
    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n\
   <xmp:CreatorTool>DJI Sphere Studio</xmp:CreatorTool>\n{body}  </rdf:Description>\n\
 </rdf:RDF>\n\
</x:xmpmeta>\n\
<?xpacket end=\"w\"?>"
    )
}

/// Estrae le proprietà di un namespace XMP (forma attributo o elemento).
pub fn parse_ns(xmp: &str, ns: &str) -> HashMap<String, String> {
    let re = Regex::new(&format!(
        r#"{ns}:(\w+)\s*=\s*"([^"]*)"|<{ns}:(\w+)>([^<]*)</{ns}:\w+>"#,
        ns = regex::escape(ns)
    ))
    .unwrap();
    let mut out = HashMap::new();
    for c in re.captures_iter(xmp) {
        if let (Some(k), Some(v)) = (c.get(1), c.get(2)) {
            out.insert(k.as_str().to_string(), v.as_str().to_string());
        } else if let (Some(k), Some(v)) = (c.get(3), c.get(4)) {
            out.insert(k.as_str().to_string(), v.as_str().trim().to_string());
        }
    }
    out
}

pub fn crop_from_gpano(g: &HashMap<String, String>, w: u32, h: u32) -> Option<PanoCrop> {
    let n = |k: &str| g.get(k).and_then(|v| v.trim().parse::<f64>().ok());
    let full_w = n("FullPanoWidthPixels")?;
    let full_h = n("FullPanoHeightPixels")?;
    if full_w <= 0.0 || full_h <= 0.0 {
        return None;
    }
    let cw = n("CroppedAreaImageWidthPixels").unwrap_or(w as f64);
    let ch = n("CroppedAreaImageHeightPixels").unwrap_or(h as f64);
    let crop = PanoCrop {
        full_w: full_w as u32,
        full_h: full_h as u32,
        crop_w: cw as u32,
        crop_h: ch as u32,
        left: n("CroppedAreaLeftPixels").unwrap_or(0.0) as u32,
        top: n("CroppedAreaTopPixels").unwrap_or(0.0) as u32,
    };
    // Se l'immagine reale ha dimensioni diverse dal crop dichiarato (ridimensionata dopo la scrittura dei metadati), scala.
    if crop.crop_w != w && crop.crop_w > 0 {
        return Some(crop.scaled_to(w, h));
    }
    Some(crop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_gpano() {
        let crop = PanoCrop { full_w: 8000, full_h: 4000, crop_w: 8000, crop_h: 2000, left: 0, top: 1000 };
        let x = build_gpano_xmp(&GPanoInput { crop, heading: 12.0, initial_view: Some(InitialView { yaw: 10.0, pitch: -5.0, fov: 80.0 }), source_count: Some(26), first_photo_date: None });
        let g = parse_ns(&x, "GPano");
        assert_eq!(g["ProjectionType"], "equirectangular");
        assert_eq!(g["UsePanoramaViewer"], "True");
        assert_eq!(g["InitialViewHeadingDegrees"], "22");
        assert_eq!(crop_from_gpano(&g, 8000, 2000), Some(crop));
        assert_eq!(crop_from_gpano(&g, 4000, 1000).unwrap().full_w, 4000);
    }
}
