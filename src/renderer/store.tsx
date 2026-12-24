// Stato globale dell'app: pagina corrente, impostazioni, selezioni condivise, notifiche.
import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import { api, onJob } from './api';
import type { AppInfo, JobEvent, Project, ScanResult, Settings, SphereGroup } from './types';

export type Page = 'home' | 'import' | 'library' | 'editor' | 'stitch' | 'export' | 'settings';
export interface Toast { id: number; kind: 'ok' | 'err' | 'info'; text: string }

interface Store {
  page: Page;
  go: (p: Page) => void;
  settings: Settings | null;
  saveSettings: (s: Settings) => Promise<void>;
  info: AppInfo | null;
  refreshInfo: () => void;
  editorId: string | null;
  openEditor: (id: string) => void;
  exportIds: string[];
  openExport: (ids: string[]) => void;
  stitchGroup: SphereGroup | null;
  openStitch: (g: SphereGroup | null) => void;
  scan: ScanResult | null;
  setScan: (s: ScanResult | null) => void;
  pendingPaths: string[] | null;
  setPendingPaths: (p: string[] | null) => void;
  libraryVersion: number;
  bumpLibrary: () => void;
  toast: (text: string, kind?: Toast['kind']) => void;
  toasts: Toast[];
  jobs: JobEvent[];
}

const Ctx = createContext<Store>(null as any);
export const useStore = () => useContext(Ctx);

export function StoreProvider({ children }: { children: ReactNode }) {
  const [page, setPage] = useState<Page>('home');
  const [settings, setSettings] = useState<Settings | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [editorId, setEditorId] = useState<string | null>(null);
  const [exportIds, setExportIds] = useState<string[]>([]);
  const [stitchGroup, setStitchGroup] = useState<SphereGroup | null>(null);
  const [scan, setScan] = useState<ScanResult | null>(null);
  const [pendingPaths, setPendingPaths] = useState<string[] | null>(null);
  const [libraryVersion, setLibraryVersion] = useState(0);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [jobs, setJobs] = useState<JobEvent[]>([]);

  const refreshInfo = useCallback(() => { api.appInfo().then(setInfo).catch(() => {}); }, []);
  useEffect(() => {
    api.getSettings().then(setSettings);
    refreshInfo();
  }, [refreshInfo]);

  useEffect(() => onJob((e) => {
    setJobs((js) => {
      const rest = js.filter((j) => j.id !== e.id);
      return e.state === 'running' ? [...rest, e] : rest;
    });
  }), []);

  const toast = useCallback((text: string, kind: Toast['kind'] = 'info') => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === 'err' ? 7000 : 3500);
  }, []);

  const value = useMemo<Store>(() => ({
    page, go: setPage, settings,
    saveSettings: async (s) => { setSettings(await api.setSettings(s)); },
    info, refreshInfo,
    editorId, openEditor: (id) => { setEditorId(id); setPage('editor'); },
    exportIds, openExport: (ids) => { setExportIds(ids); setPage('export'); },
    stitchGroup, openStitch: (g) => { setStitchGroup(g); setPage('stitch'); },
    scan, setScan, pendingPaths, setPendingPaths,
    libraryVersion, bumpLibrary: () => { setLibraryVersion((v) => v + 1); refreshInfo(); },
    toast, toasts, jobs,
  }), [page, settings, info, refreshInfo, editorId, exportIds, stitchGroup, scan, pendingPaths, libraryVersion, toast, toasts, jobs]);

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export type { Project };
