import { useCallback, useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { api, formatBytes, formatDate, waitJob } from '../api';
import { Icon } from '../components/icons';
import { FolderSelect } from '../components/Folders';
import { FileThumb } from '../components/PanoCard';
import { Alert, Progress } from '../components/ui';
import { useT, LangContext } from '../i18n';
import { useContext } from 'react';
import { useStore } from '../store';
import type { ImageMeta, ScanResult, SphereGroup } from '../types';

export default function Import() {
  const t = useT();
  const lang = useContext(LangContext);
  const { scan, setScan, pendingPaths, setPendingPaths, toast, bumpLibrary, openStitch, openEditor, go } = useStore();
  const [busy, setBusy] = useState<{ p: number; label: string } | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [forced, setForced] = useState<Set<string>>(new Set());
  const [over, setOver] = useState(false);
  const [folder, setFolder] = useState<number | null>(null);

  const runScan = useCallback(async (paths: string[]) => {
    setBusy({ p: 0, label: t('import.scanning', { n: paths.length }) });
    try {
      const id = await api.scanStart(paths);
      const ev = await waitJob(id, (e) => setBusy({ p: e.progress, label: t('import.scanning', { n: paths.length }) }));
      if (ev.state === 'done') {
        const r = ev.result as ScanResult;
        setScan(r);
        setSelected(new Set(r.panoramas.map((m) => m.path)));
        setForced(new Set());
      } else if (ev.state === 'error') toast(ev.error ?? t('common.error'), 'err');
    } finally { setBusy(null); }
  }, [setScan, t, toast]);

  useEffect(() => {
    if (pendingPaths?.length) { const p = pendingPaths; setPendingPaths(null); runScan(p); }
  }, [pendingPaths, runScan, setPendingPaths]);

  const pick = async (dir: boolean) => {
    const r = await open({ multiple: !dir, directory: dir, filters: dir ? undefined : [{ name: 'Immagini', extensions: ['jpg', 'jpeg', 'JPG', 'JPEG', 'tif', 'tiff', 'png'] }] });
    if (!r) return;
    runScan(Array.isArray(r) ? r : [r]);
  };

  const doImport = async () => {
    const paths = [...selected, ...forced];
    if (!paths.length) return;
    setBusy({ p: 0, label: t('import.importing') });
    try {
      const id = await api.importStart(paths, forced.size > 0);
      const ev = await waitJob(id, (e) => setBusy({ p: e.progress, label: t('import.importing') }));
      if (ev.state === 'done') {
        const { projects, errors } = ev.result as { projects: { id: string }[]; errors: { path: string; message: string }[] };
        if (folder !== null && projects.length) await api.libraryMove(projects.map((p) => p.id), folder).catch((e) => toast(String(e), 'err'));
        bumpLibrary();
        if (projects.length) toast(t('import.done', { n: projects.length }), 'ok');
        errors.forEach((e) => toast(e.message, 'err'));
        if (projects.length === 1) openEditor(projects[0].id);
        else if (projects.length) go('library');
      } else if (ev.state === 'error') toast(ev.error ?? '', 'err');
    } finally { setBusy(null); }
  };

  const toggle = (set: Set<string>, setter: (s: Set<string>) => void, p: string) => {
    const n = new Set(set); n.has(p) ? n.delete(p) : n.add(p); setter(n);
  };

  return (
    <div className="page" data-testid="page-import"
      onDragOver={(e) => { e.preventDefault(); setOver(true); }} onDragLeave={() => setOver(false)} onDrop={() => setOver(false)}>
      <div className="page-head">
        <div><h1>{t('nav.import')}</h1><p>{t('import.originals')}</p></div>
        {scan && <button className="btn" onClick={() => setScan(null)}>{t('import.again')}</button>}
      </div>

      {busy && <div className="card" style={{ marginBottom: 18 }}><div className="row" style={{ marginBottom: 10 }}><b>{busy.label}</b><span className="faint grow" style={{ textAlign: 'right' }}>{Math.round(busy.p * 100)}%</span></div><Progress value={busy.p} indeterminate={busy.p === 0} /></div>}

      {!scan && !busy && (
        <div className={`drop${over ? ' over' : ''}`}>
          <div className="ic"><Icon name="import" /></div>
          <h2>{t('drop.title')}</h2>
          <p className="muted">{t('drop.subtitle')}</p>
          <div className="row" style={{ justifyContent: 'center', marginTop: 18 }}>
            <button className="btn primary big" onClick={() => pick(true)} data-testid="pick-folder"><Icon name="folder" />{t('import.folder')}</button>
            <button className="btn big" onClick={() => pick(false)}><Icon name="file" />{t('import.files')}</button>
          </div>
        </div>
      )}

      {scan && !busy && (
        <>
          <p className="faint small">{t('import.scanned', { n: scan.scanned })}</p>
          {!scan.panoramas.length && !scan.groups.length && !scan.others.length && <div className="card muted" style={{ marginTop: 12 }}>{t('import.nothing')}</div>}

          {scan.groups.length > 0 && (
            <div className="section">
              <div className="section-head"><h2>{t('import.groups')}</h2><span className="badge accent">{scan.groups.length}</span></div>
              <div className="col">{scan.groups.map((g) => <GroupCard key={g.id} g={g} onStitch={() => openStitch(g)} />)}</div>
            </div>
          )}

          {scan.panoramas.length > 0 && (
            <div className="section">
              <div className="section-head">
                <h2 style={{ whiteSpace: 'nowrap' }}>{t('import.panoramas')}</h2><span className="badge accent">{scan.panoramas.length}</span>
                <span className="grow" />
                <span className="small muted" style={{ whiteSpace: 'nowrap' }}>{t('folder.importInto')}</span>
                <FolderSelect value={folder} onChange={setFolder} testid="import-folder" />
                <button className="btn primary" disabled={!selected.size && !forced.size} onClick={doImport} data-testid="import-selected">{t('import.importSelected', { n: selected.size + forced.size })}</button>
              </div>
              <div className="thumbs">
                {scan.panoramas.map((m) => (
                  <div key={m.path} className={`pano-card${selected.has(m.path) ? ' selected' : ''}`} onClick={() => toggle(selected, setSelected, m.path)}>
                    <FileThumb path={m.path} className="img" />
                    <span className="badge">{m.gpano?.crop && (m.gpano.crop.cropH < m.gpano.crop.fullH || m.gpano.crop.cropW < m.gpano.crop.fullW) ? t('import.cropped') : t('import.equirectBadge')}</span>
                    <span className="check">{selected.has(m.path) && <Icon name="check" size={14} />}</span>
                    <div className="body">
                      <div className="title">{m.name}</div>
                      <div className="meta"><span>{m.width}×{m.height}</span><span>{formatBytes(m.size)}</span><span>{formatDate(m.captureDate, lang)}</span>{m.gps && <span>GPS</span>}{m.model && <span>{m.model}</span>}</div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {scan.others.length > 0 && (
            <div className="section">
              <div className="section-head"><h2>{t('import.others')}</h2><span className="badge">{scan.others.length}</span></div>
              <p className="muted small" style={{ marginBottom: 10 }}>{t('import.othersHint')}</p>
              <div className="list">
                {scan.others.slice(0, 200).map((m) => (
                  <div className="list-item" key={m.path}>
                    <FileThumb path={m.path} />
                    <div className="grow"><div>{m.name}</div><div className="small faint">{m.width}×{m.height} · {m.kindReason}</div></div>
                    {m.width / m.height > 2.05 && (
                      <label className="row small"><input type="checkbox" checked={forced.has(m.path)} onChange={() => toggle(forced, setForced, m.path)} />{t('import.forcePartial')}</label>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}

          {scan.errors.length > 0 && (
            <div className="section">
              <div className="section-head"><h2>{t('import.errors')}</h2><span className="badge err">{scan.errors.length}</span></div>
              <div className="list">{scan.errors.slice(0, 100).map((e) => <div className="list-item small" key={e.path}><Icon name="alert" size={16} /><div><div>{e.path.split(/[\\/]/).pop()}</div><div className="faint">{e.message}</div></div></div>)}</div>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function GroupCard({ g, onStitch }: { g: SphereGroup; onStitch: () => void }) {
  const t = useT();
  const lang = useContext(LangContext);
  const ok = g.coverage.complete;
  return (
    <div className="card" data-testid="sphere-group">
      <div className="row" style={{ marginBottom: 12 }}>
        <div className="grow">
          <div className="row"><h3 style={{ margin: 0 }}>{g.folder.split(/[\\/]/).slice(-2).join('/')}</h3>
            <span className={`badge ${ok ? 'ok' : 'err'}`}>{ok ? t('import.complete') : t('import.incomplete')}</span></div>
          <div className="small faint" style={{ marginTop: 3 }}>
            {g.files.length} {t('import.shots')} · {g.model ?? 'DJI'} · {formatDate(g.captureDate, lang)} · {t('import.rows')}: {g.rows.map((r) => `${r.pitch}°×${r.count}`).join(', ')}
          </div>
        </div>
        <button className="btn primary" onClick={onStitch} data-testid="open-stitch">{t('import.openStitch')}</button>
      </div>
      <div className="strip">{g.files.slice(0, 40).map((f: ImageMeta) => <FileThumb key={f.path} path={f.path} title={f.name} />)}</div>
      {!ok && <div style={{ marginTop: 10 }}><Alert kind="err">{t('stitch.incompleteMsg')}</Alert></div>}
    </div>
  );
}
