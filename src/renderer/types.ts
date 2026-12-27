// Tipi corrispondenti alle strutture Rust (src-tauri/src/types.rs, serializzate in camelCase).
import type { Crop, Edits, View } from './viewer/PanoViewer';
export type { Crop, Edits, View };

export interface Gps { lat: number; lon: number; alt?: number | null }
export interface Ypr { yaw: number; pitch: number; roll: number }
export type FileKind = 'equirect' | 'sphere-source' | 'photo' | 'unsupported';

export interface ImageMeta {
  path: string; name: string; size: number; mtimeMs: number; format: string;
  width: number; height: number; make?: string; model?: string; captureDate?: string;
  focalLength?: number; focalLength35?: number; gps?: Gps; gimbal?: Ypr; flight?: Ypr;
  gpano?: { projection?: string; heading?: number; crop?: Crop };
  kind: FileKind; kindReason: string;
}
export interface Gap { yaw: number; pitch: number; areaDeg2: number }
export interface Coverage { covered: number; gaps: Gap[]; smallHoles: number; skyFillFrom: number | null; nadirFill: boolean; complete: boolean; missingMetadata: string[] }
export interface Footprint { file: string; outline: [number, number][] }
export interface SphereGroup { id: string; folder: string; files: ImageMeta[]; captureDate?: string; model?: string; rows: { pitch: number; count: number }[]; coverage: Coverage; footprints: Footprint[] }
export interface ScanResult { panoramas: ImageMeta[]; groups: SphereGroup[]; others: ImageMeta[]; errors: { path: string; message: string }[]; scanned: number }

export interface StitchOptions { name: string; outputWidth: number; refine: boolean; exposureCompensation: boolean; fillSky: boolean; blendSharpness: number; force: boolean; focal35Override?: number | null }
export interface StitchReport {
  ok: boolean; status: 'success' | 'warning' | 'failed'; images: number; width: number; height: number;
  alignment: { meanScore: number; minScore: number; scoredImages: number; maxAdjustDeg: number; meanAdjustDeg: number };
  coverage: Coverage; warnings: string[]; errors: string[]; durationMs: number;
  poses: { file: string; yaw: number; pitch: number; roll: number; score?: number | null; gain: [number, number, number] }[];
}

export interface Project {
  id: string; name: string; kind: 'imported' | 'stitched'; createdAt: string; updatedAt: string; captureDate?: string | null;
  masterFile: string; masterFormat: string; displayFile: string; previewFile: string; thumbFile: string;
  width: number; height: number; fileSize: number; crop: Crop; gps?: Gps | null; cameraModel?: string | null;
  sourcePath?: string | null; sources: string[]; edits: Edits; view: View; stitchReport?: StitchReport | null; heading: number; folderId?: number | null;
}
export interface Folder { id: number; name: string; count: number }
export interface LibraryQuery { search?: string; kind?: 'all' | 'imported' | 'stitched'; gps?: 'all' | 'with' | 'without'; sort?: string; /** 0 = senza cartella */ folder?: number | null }

export type ExportFormat = 'jpg' | 'tiff' | 'png' | 'mp4' | 'html';
export interface ExportOptions {
  format: ExportFormat; projectIds: string[]; destination: string; applyEdits: boolean; width?: number | null;
  jpegQuality?: number; tiffCompression?: 'none' | 'deflate'; padToFull?: boolean; preserveExif?: boolean;
  codec?: 'h264' | 'h265'; fps?: number; secondsPerPano?: number; rotationDegPerSec?: number; crossfade?: number;
  zip?: boolean; htmlMaxWidth?: number; title?: string;
}

export interface Settings {
  language: 'it' | 'en'; stitchWidth: number; blendSharpness: number; jpegQuality: number;
  viewerSensitivity: number; invertDrag: boolean; autoRotateSpeed: number; maxThreads: number; onboardingDone: boolean; checkUpdatesOnStart: boolean;
}

export interface JobEvent { id: string; kind: string; label: string; progress: number; stage: string; state: 'running' | 'done' | 'error' | 'cancelled'; error?: string | null; result?: any }

export interface AppInfo {
  version: string; releasesUrl?: string | null; platform: string; arch: string; libraryPath: string; cachePath: string; projects: number; threads: number;
  ffmpeg: { available: boolean; h265: boolean; version?: string | null };
}

export interface UninstallPlan { supported: boolean; reason?: string | null; method: string; appPath?: string | null; libraryPath: string; dataPaths: string[] }

export const DEFAULT_EDITS: Edits = { yaw: 0, pitch: 0, roll: 0, exposure: 0, contrast: 0, saturation: 0 };
