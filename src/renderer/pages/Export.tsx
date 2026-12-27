import { useEffect, useState } from 'react';
import { open, save } from '@tauri-apps/plugin-dialog';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { api, url, waitJob } from '../api';
import { Icon } from '../components/icons';
import { ProjectCard } from '../components/PanoCard';
import { Alert, Empty, Progress, Seg, Slider, Toggle } from '../components/ui';
import { Key, useT } from '../i18n';
import { useStore } from '../store';
import type { ExportFormat, ExportOptions, Project } from '../types';

const FORMATS: { f: ExportFormat; icon: string }[] = [
  { f: 'jpg', icon: 'image' }, { f: 'tiff', icon: 'image' }, { f: 'png', icon: 'image' }, { f: 'mp4', icon: 'video' }, { f: 'html', icon: 'package' },
];
const EXT: Record<ExportFormat, string> = { jpg: 'jpg', tiff: 'tif', png: 'png', mp4: 'mp4', html: '' };

function safeName(s: string) { return s.replace(/[\\/:*?"<>|]+/g, '_').trim() || 'panorama'; }

export default function Export() {
  const t = useT();
  const { exportIds, openExport, settings, info, toast } = useStore();
  const [projects, setProjects] = useState<Project[]>([]);
  const [all, setAll] = useState<Project[] | null>(null);
  const [picking, setPicking] = useState(false);
  const [format, setFormat] = useState<ExportFormat>('jpg');
  const [o, setO] = useState<Omit<ExportOptions, 'format' | 'projectIds' | 'destination'>>({
    applyEdits: true, width: null, jpegQuality: settings?.jpegQuality ?? 92, tiffCompression: 'deflate', padToFull: false, preserveExif: false,
    codec: 'h264', fps: 30, secondsPerPano: 12, rotationDegPerSec: 20, crossfade: 1, zip: true, htmlMaxWidth: 8192, title: '',
  });
  const [run, setRun] = useState<{ p: number; stage: string; id: string } | null>(null);
  const [done, setDone] = useState<{ outputs: string[]; warnings: string[] } | null>(null);

  useEffect(() => {
    Promise.all(exportIds.map((id) => api.libraryGet(id).catch(() => null))).then((ps) => setProjects(ps.filter(Boolean) as Project[]));
  }, [exportIds]);
  useEffect(() => { if (picking || !exportIds.length) api.libraryList({ sort: 'created' }).then(setAll); }, [picking, exportIds.length]);

  const multi = format === 'mp4';
  const sel = multi ? projects : projects.slice(0, 1);
  const first = sel[0];
  const ff = info?.ffmpeg;
  const cropped = first && (first.crop.cropW < first.crop.fullW || first.crop.cropH < first.crop.fullH);
  const maxW = format === 'mp4' ? (o.codec === 'h265' ? 8192 : 4096) : undefined;
  const widths = first ? [null, 16384, 12288, 8192, 6144, 4096, 2048].filter((w) => w === null || w < first.crop.fullW) : [];

  const exportNow = async () => {
    if (!first) return;
    setDone(null);
    let destination: string | null;
    const base = safeName(sel.length > 1 ? 'panorami_360' : first.name);
    if (format === 'html') {
      const d = await open({ directory: true, title: t('export.chooseDest') });
      destination = Array.isArray(d) ? d[0] : d;
    } else {
      const ext = EXT[format];
      destination = await save({ defaultPath: `${base}_360.${ext}`, filters: [{ name: format.toUpperCase(), extensions: format === 'tiff' ? ['tif', 'tiff'] : [ext] }] });
    }
    if (!destination) return;
    const opts: ExportOptions = { ...o, format, projectIds: sel.map((p) => p.id), destination, title: o.title?.trim() || first.name };
    try {
      const id = await api.exportStart(opts);
      setRun({ p: 0, stage: 'preparazione', id });
      const ev = await waitJob(id, (e) => setRun({ p: e.progress, stage: e.stage, id }));
      setRun(null);
      if (ev.state === 'done') { setDone(ev.result); toast(t('export.done'), 'ok'); }
      else if (ev.state === 'error') toast(`${t('export.failed')}: ${ev.error}`, 'err');
    } catch (e) { setRun(null); toast(String(e), 'err'); }
  };

  const stageLabel = (s: string) => { const k = `stitch.stage.${s}` as Key; const v = t(k); return v === k ? s : v; };

  if (!projects.length || picking) {
    return (
      <div className="page" data-testid="page-export">
        <div className="page-head"><div><h1>{t('export.title')}</h1><p>{t('common.selectProject')}</p></div>{picking && <button className="btn" onClick={() => setPicking(false)}>{t('common.back')}</button>}</div>
        {all && all.length === 0 && <Empty icon="export">{t('home.empty')}</Empty>}
        <div className="thumbs">
          {all?.map((p) => {
            const on = exportIds.includes(p.id);
            return <ProjectCard key={p.id} p={p} selected={on} onClick={() => { if (picking) openExport(on ? exportIds.filter((x) => x !== p.id) : [...exportIds, p.id]); else openExport([p.id]); }} />;
          })}
        </div>
      </div>
    );
  }

  return (
    <div className="page" data-testid="page-export">
      <div className="page-head"><div><h1>{t('export.title')}</h1><p>{t('common.offline')}</p></div></div>
      <div className="grid" style={{ gridTemplateColumns: 'minmax(0, 1.5fr) minmax(300px, 1fr)', alignItems: 'start' }}>
        <div className="col" style={{ gap: 16 }}>
          <div className="card">
            <h3>{t('export.format')}</h3>
            <div className="format-grid">
              {FORMATS.map(({ f, icon }) => (
                <div key={f} className={`format${format === f ? ' on' : ''}`} onClick={() => setFormat(f)} data-testid={`format-${f}`}>
                  <b className="row" style={{ gap: 7 }}><Icon name={icon} size={16} />{t(`export.${f}` as Key)}</b>
                  <span>{t(`export.${f}Desc` as Key)}</span>
                </div>
              ))}
            </div>
          </div>
          <div className="card">
            <div className="row" style={{ marginBottom: 12 }}><h3 style={{ margin: 0 }} className="grow">{multi ? t('export.slideshow') : t('export.source')}</h3>
              {multi ? <button className="btn" onClick={() => setPicking(true)}>{t('export.addPano')}</button> : <button className="btn ghost" onClick={() => setPicking(true)}>{t('common.chooseFromLibrary')}</button>}</div>
            <div className="col">
              {sel.map((p) => (
                <div key={p.id} className="list-item" style={{ border: '1px solid var(--line)', borderRadius: 10 }}>
                  <div className="mini-thumb" style={{ width: 96, height: 48, backgroundImage: `url("${url.project(p, p.thumbFile)}")` }} />
                  <div className="grow"><b>{p.name}</b><div className="small faint">{p.width}×{p.height}{(p.crop.cropW < p.crop.fullW || p.crop.cropH < p.crop.fullH) ? ` · ${t('import.cropped')}` : ''}</div></div>
                  {multi && sel.length > 1 && <button className="icon-btn" onClick={() => openExport(exportIds.filter((x) => x !== p.id))}><Icon name="x" size={16} /></button>}
                </div>
              ))}
            </div>
          </div>
          {run && <div className="card"><div className="row" style={{ marginBottom: 10 }}><b className="grow">{stageLabel(run.stage)}</b><span className="faint">{Math.round(run.p * 100)}%</span><button className="btn ghost" onClick={() => api.jobCancel(run.id)}>{t('common.cancel')}</button></div><Progress value={run.p} /></div>}
          {done && (
            <div className="card" data-testid="export-done">
              <Alert kind="ok">{t('export.done')}</Alert>
              <div className="col" style={{ marginTop: 10 }}>
                {done.outputs.map((p) => <div key={p} className="row small"><span className="grow" style={{ wordBreak: 'break-all' }}>{p}</span><button className="btn" onClick={() => revealItemInDir(p)}><Icon name="folder" />{t('common.reveal')}</button></div>)}
                {done.warnings.map((w, i) => <Alert key={i} kind="warn">{w}</Alert>)}
              </div>
            </div>
          )}
        </div>

        <div className="card col" style={{ gap: 14 }}>
          <h3 style={{ margin: 0 }}>{t('export.options')}</h3>
          <Toggle checked={o.applyEdits} onChange={(v) => setO({ ...o, applyEdits: v })} label={t('export.applyEdits')} />
          {format !== 'html' && first && (
            <div className="field"><label>{t('export.width')}</label>
              <select className="input" value={o.width ?? ''} onChange={(e) => setO({ ...o, width: e.target.value ? Number(e.target.value) : null })}>
                {widths.filter((w) => !maxW || w === null || w <= maxW).map((w) => <option key={String(w)} value={w ?? ''}>{w === null ? (maxW ? `Auto (≤ ${maxW} px)` : t('export.original', { w: first.crop.fullW })) : `${w} × ${w / 2}`}</option>)}
              </select>
            </div>
          )}
          {format === 'jpg' && <>
            <Slider label={t('export.quality')} value={o.jpegQuality ?? 92} min={60} max={100} step={1} onChange={(v) => setO({ ...o, jpegQuality: v })} />
            <Toggle checked={!!o.preserveExif} onChange={(v) => setO({ ...o, preserveExif: v })} label={t('export.preserveExif')} />
          </>}
          {format === 'tiff' && <div className="field"><label>{t('export.compression')}</label><Seg value={o.tiffCompression ?? 'deflate'} onChange={(v) => setO({ ...o, tiffCompression: v })} options={[{ value: 'deflate', label: t('export.deflate') }, { value: 'none', label: t('export.uncompressed') }]} /></div>}
          {(format === 'jpg' || format === 'tiff' || format === 'png') && cropped && <Toggle checked={!!o.padToFull} onChange={(v) => setO({ ...o, padToFull: v })} label={t('export.padFull')} />}
          {format === 'mp4' && <>
            {!ff?.available && <Alert kind="err">{t('export.noFfmpeg')}</Alert>}
            <div className="field"><label>{t('export.codec')}</label><Seg value={o.codec ?? 'h264'} onChange={(v) => setO({ ...o, codec: v, width: null })} options={[{ value: 'h264', label: 'H.264' }, { value: 'h265', label: 'H.265 / HEVC', disabled: !ff?.h265 }]} /></div>
            <span className="small faint">{o.codec === 'h264' ? t('export.limitH264') : 'H.265: max 8192 px'}</span>
            <Slider label={t('export.duration')} value={o.secondsPerPano ?? 12} min={3} max={60} step={1} onChange={(v) => setO({ ...o, secondsPerPano: v })} />
            <Slider label={t('export.rotation')} value={o.rotationDegPerSec ?? 20} min={0} max={60} step={1} onChange={(v) => setO({ ...o, rotationDegPerSec: v })} />
            {sel.length > 1 && <Slider label={t('export.crossfade')} value={o.crossfade ?? 1} min={0} max={3} step={0.25} onChange={(v) => setO({ ...o, crossfade: v })} />}
            <div className="field"><label>{t('export.fps')}</label><Seg value={o.fps ?? 30} onChange={(v) => setO({ ...o, fps: v })} options={[24, 25, 30, 60].map((v) => ({ value: v, label: String(v) }))} /></div>
            <span className="small faint">{t('export.seconds', { n: Math.round((o.secondsPerPano ?? 12) * sel.length) })}</span>
          </>}
          {format === 'html' && <>
            <div className="field"><label>{t('export.htmlTitle')}</label><input className="input" value={o.title} placeholder={first?.name} onChange={(e) => setO({ ...o, title: e.target.value })} /></div>
            <div className="field"><label>{t('export.htmlMax')}</label><Seg value={o.htmlMaxWidth ?? 8192} onChange={(v) => setO({ ...o, htmlMaxWidth: v })} options={[4096, 8192, 16384].map((v) => ({ value: v, label: `${v / 1024}K` }))} /></div>
            <Toggle checked={!!o.zip} onChange={(v) => setO({ ...o, zip: v })} label={t('export.zip')} />
            <span className="small faint">{t('export.htmlInfo')}</span>
          </>}
          <button className="btn primary big" style={{ marginTop: 6 }} disabled={!!run || !first || (format === 'mp4' && !ff?.available)} onClick={exportNow} data-testid="export-run"><Icon name="export" />{t('export.run')}</button>
        </div>
      </div>
    </div>
  );
}
