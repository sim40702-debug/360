// Ponte verso il backend Rust (comandi Tauri ed eventi dei job).
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { AppInfo, ExportOptions, Folder, JobEvent, LibraryQuery, Project, Settings, StitchOptions, UninstallPlan, Edits, View, Coverage, Footprint } from './types';

const isWindows = navigator.userAgent.includes('Windows');
const DSS: string = (window as any).__DSS_BASE__ ?? (isWindows ? 'http://dss.localhost' : 'dss://localhost');

export const url = {
  project: (p: Project, file: string) => `${DSS}/library/${encodeURIComponent(p.id)}/${encodeURIComponent(file)}?v=${encodeURIComponent(p.updatedAt)}`,
  cache: (name: string) => `${DSS}/cache/${encodeURIComponent(name)}`,
};

export const api = {
  appInfo: () => invoke<AppInfo>('app_info'),
  getSettings: () => invoke<Settings>('get_settings'),
  setSettings: (settings: Settings) => invoke<Settings>('set_settings', { settings }),
  takePendingOpen: () => invoke<string[]>('take_pending_open'),
  clearCache: () => invoke<number>('clear_cache'),
  scanStart: (paths: string[]) => invoke<string>('scan_start', { paths }),
  thumbnail: (path: string) => invoke<string>('thumbnail', { path }),
  importStart: (paths: string[], forcePartial = false) => invoke<string>('import_start', { paths, forcePartial }),
  stitchCheck: (files: string[], options: StitchOptions) => invoke<{ coverage: Coverage; footprints: Footprint[] }>('stitch_check', { files, options }),
  stitchStart: (files: string[], options: StitchOptions, preview: boolean) => invoke<string>('stitch_start', { files, options, preview }),
  libraryList: (query: LibraryQuery) => invoke<Project[]>('library_list', { query }),
  libraryGet: (id: string) => invoke<Project>('library_get', { id }),
  libraryRename: (id: string, name: string) => invoke<Project>('library_rename', { id, name }),
  libraryDelete: (id: string) => invoke<void>('library_delete', { id }),
  libraryMove: (ids: string[], folder: number | null) => invoke<void>('library_move', { ids, folder }),
  folderList: () => invoke<Folder[]>('folder_list'),
  folderCreate: (name: string) => invoke<Folder>('folder_create', { name }),
  folderRename: (id: number, name: string) => invoke<void>('folder_rename', { id, name }),
  folderDelete: (id: number) => invoke<void>('folder_delete', { id }),
  libraryUpdateView: (id: string, edits: Edits, view: View) => invoke<Project>('library_update_view', { id, edits, view }),
  libraryMasterPath: (id: string) => invoke<string>('library_master_path', { id }),
  exportStart: (options: ExportOptions) => invoke<string>('export_start', { options }),
  jobCancel: (id: string) => invoke<boolean>('job_cancel', { id }),
  uninstallPlan: () => invoke<UninstallPlan>('uninstall_plan'),
  uninstallRun: (removeLibrary: boolean) => invoke<void>('uninstall_run', { removeLibrary }),
};

// ----------------------------------------------------------------- job

type JobListener = (e: JobEvent) => void;
const listeners = new Set<JobListener>();
const waiters = new Map<string, { resolve: (v: JobEvent) => void; onProgress?: JobListener }>();
const early = new Map<string, JobEvent>();
export const jobs = new Map<string, JobEvent>();

listen<JobEvent>('job', ({ payload }) => {
  jobs.set(payload.id, payload);
  listeners.forEach((l) => l(payload));
  const w = waiters.get(payload.id);
  if (w) {
    w.onProgress?.(payload);
    if (payload.state !== 'running') { waiters.delete(payload.id); w.resolve(payload); setTimeout(() => jobs.delete(payload.id), 4000); }
  } else if (payload.state !== 'running') {
    early.set(payload.id, payload);
  }
});

export function onJob(l: JobListener) { listeners.add(l); return () => { listeners.delete(l); }; }

/** Attende la fine di un job, notificando l'avanzamento. */
export function waitJob(id: string, onProgress?: JobListener): Promise<JobEvent> {
  const done = early.get(id);
  if (done) { early.delete(id); return Promise.resolve(done); }
  return new Promise((resolve) => waiters.set(id, { resolve, onProgress }));
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ['KB', 'MB', 'GB', 'TB'];
  let v = n / 1024, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${u[i]}`;
}

export function formatDate(iso?: string | null, lang = 'it'): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString(lang === 'it' ? 'it-IT' : 'en-GB', { day: '2-digit', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}

export function formatGps(g?: { lat: number; lon: number; alt?: number | null } | null): string {
  if (!g) return '—';
  const f = (v: number, p: string, n: string) => `${Math.abs(v).toFixed(5)}° ${v >= 0 ? p : n}`;
  return `${f(g.lat, 'N', 'S')}, ${f(g.lon, 'E', 'W')}${g.alt != null ? ` · ${Math.round(g.alt)} m` : ''}`;
}

export function mp(w: number, h: number) { return `${w}×${h} · ${((w * h) / 1e6).toFixed(1)} MP`; }
