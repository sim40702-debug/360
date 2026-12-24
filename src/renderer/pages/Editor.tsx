import { useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { api, mp, url } from '../api';
import { Icon } from '../components/icons';
import { ProjectCard } from '../components/PanoCard';
import { Empty, Slider } from '../components/ui';
import { useT } from '../i18n';
import { useStore } from '../store';
import { PanoViewer } from '../viewer/PanoViewer';
import { DEFAULT_EDITS, type Edits, type Project, type View } from '../types';

export default function Editor() {
  const t = useT();
  const { editorId, openEditor, settings, toast, bumpLibrary, openExport } = useStore();
  const [project, setProject] = useState<Project | null>(null);
  const [list, setList] = useState<Project[] | null>(null);
  const [edits, setEdits] = useState<Edits>(DEFAULT_EDITS);
  const [view, setView] = useState<View>({ yaw: 0, pitch: 0, fov: 90 });
  const [load, setLoad] = useState<string>('loading');
  const [auto, setAuto] = useState(false);
  const [speed, setSpeed] = useState(settings?.autoRotateSpeed ?? 6);
  const [panel, setPanel] = useState(true);
  const [full, setFull] = useState(false);
  const stage = useRef<HTMLDivElement>(null);
  const viewer = useRef<PanoViewer | null>(null);

  useEffect(() => {
    if (!editorId) { api.libraryList({ sort: 'created' }).then(setList); return; }
    api.libraryGet(editorId).then((p) => { setProject(p); setEdits(p.edits); }).catch((e) => toast(String(e), 'err'));
  }, [editorId, toast]);

  useEffect(() => {
    if (!project || !stage.current) return;
    const v = new PanoViewer(stage.current, {
      sensitivity: settings?.viewerSensitivity ?? 1, invertDrag: settings?.invertDrag ?? false, autoRotateSpeed: speed,
      onViewChange: setView, onLoadState: (s, info) => { setLoad(s); if (s === 'error') toast(`${t('common.error')}: ${info}`, 'err'); },
    });
    viewer.current = v;
    v.setEdits(project.edits);
    v.setView(project.view, true);
    v.load({ preview: url.project(project, project.previewFile), full: url.project(project, project.displayFile) }, project.crop);
    (window as any).__viewer = v; // per i test automatici
    return () => { v.dispose(); viewer.current = null; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id]);

  useEffect(() => { viewer.current?.setEdits(edits); }, [edits]);
  useEffect(() => { if (viewer.current) viewer.current.opts.autoRotateSpeed = speed; }, [speed]);

  const toggleFull = async () => {
    const w = getCurrentWindow();
    const f = !(await w.isFullscreen());
    await w.setFullscreen(f);
    setFull(f);
    setPanel(!f);
  };
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === 'INPUT') return;
      if (e.key === 'f' || e.key === 'F') toggleFull();
      if (e.key === 'Escape' && full) toggleFull();
      if (e.key === ' ' && viewer.current) { e.preventDefault(); const a = !viewer.current.isAutoRotating(); viewer.current.setAutoRotate(a); setAuto(a); }
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  });
  useEffect(() => () => { getCurrentWindow().setFullscreen(false).catch(() => {}); }, []);

  if (!editorId || !project) {
    return (
      <div className="page" data-testid="page-editor">
        <div className="page-head"><div><h1>{t('nav.editor')}</h1><p>{t('editor.noProject')}</p></div></div>
        {list && list.length === 0 && <Empty icon="editor">{t('home.empty')}</Empty>}
        <div className="thumbs">{list?.map((p) => <ProjectCard key={p.id} p={p} onClick={() => openEditor(p.id)} />)}</div>
      </div>
    );
  }

  const dirty = JSON.stringify(edits) !== JSON.stringify(project.edits);
  const save = async (newView?: View) => {
    try {
      const p = await api.libraryUpdateView(project.id, edits, newView ?? project.view);
      setProject(p);
      bumpLibrary();
      toast(newView ? t('editor.initialSaved') : t('editor.saved'), 'ok');
    } catch (e) { toast(String(e), 'err'); }
  };
  const fmtDeg = (v: number) => `${v.toFixed(1)}°`;

  return (
    <div className="page full" data-testid="page-editor">
      <div className={`editor${panel ? '' : ' nopanel'}`}>
        <div className="stage">
          <div ref={stage} style={{ position: 'absolute', inset: 0 }} data-testid="viewer" />
          <div className="stage-top">
            <div className="glass stage-title">{project.name}</div>
            {load === 'preview' && <span className="glass small" style={{ padding: '6px 10px' }}>{t('editor.loadingFull')}</span>}
            <span className="grow" />
            <button className="icon-btn glass" onClick={() => setPanel(!panel)} title={t('editor.adjust')}><Icon name="sliders" /></button>
          </div>
          <div className="toolbar glass">
            <button className="icon-btn" onClick={() => viewer.current?.zoomBy(0.8)} title={t('editor.zoomIn')}><Icon name="zoomIn" /></button>
            <button className="icon-btn" onClick={() => viewer.current?.zoomBy(1.25)} title={t('editor.zoomOut')}><Icon name="zoomOut" /></button>
            <span className="sep" />
            <button className={`icon-btn${auto ? ' on' : ''}`} onClick={() => { const a = !auto; viewer.current?.setAutoRotate(a); setAuto(a); }} title={t('editor.autorotate')} data-testid="autorotate"><Icon name="rotate" /></button>
            <input type="range" min={1} max={40} step={1} value={speed} onChange={(e) => setSpeed(Number(e.target.value))} title={`${t('editor.speed')}: ${speed}°/s`} />
            <span className="sep" />
            <button className="icon-btn" onClick={() => viewer.current?.resetView()} title={t('editor.reset')} data-testid="reset-view"><Icon name="reset" /></button>
            <button className="icon-btn" onClick={toggleFull} title={`${t('editor.fullscreen')} (F)`}><Icon name="full" /></button>
          </div>
          <div className="hud glass" data-testid="hud">yaw {view.yaw.toFixed(0)}° · pitch {view.pitch.toFixed(0)}° · FOV {view.fov.toFixed(0)}°</div>
        </div>
        {panel && (
          <aside className="side">
            <div>
              <h3>{t('editor.info')}</h3>
              <dl className="kv"><dt>{t('lib.resolution')}</dt><dd>{mp(project.width, project.height)}</dd><dt>{t('lib.kind')}</dt><dd>{t(project.kind === 'stitched' ? 'kind.stitched' : 'kind.imported')}</dd></dl>
              <p className="small faint" style={{ marginTop: 10 }}>{t('editor.help')}</p>
            </div>
            <div>
              <button className="btn" style={{ width: '100%' }} onClick={() => viewer.current && save(viewer.current.getView())} data-testid="set-initial"><Icon name="target" />{t('editor.setInitial')}</button>
            </div>
            <div className="col">
              <h3>{t('editor.orientation')}</h3>
              <Slider label={t('editor.heading')} value={edits.yaw} min={-180} max={180} step={0.5} format={fmtDeg} onChange={(v) => setEdits({ ...edits, yaw: v })} />
              <Slider label={t('editor.tilt')} value={edits.pitch} min={-20} max={20} step={0.1} format={fmtDeg} onChange={(v) => setEdits({ ...edits, pitch: v })} />
              <Slider label={t('editor.roll')} value={edits.roll} min={-20} max={20} step={0.1} format={fmtDeg} onChange={(v) => setEdits({ ...edits, roll: v })} />
              <p className="small faint">{t('editor.horizonHint')}</p>
            </div>
            <div className="col">
              <h3>{t('editor.adjust')}</h3>
              <Slider label={t('editor.exposure')} value={edits.exposure} min={-2} max={2} step={0.05} format={(v) => `${v > 0 ? '+' : ''}${v.toFixed(2)} EV`} onChange={(v) => setEdits({ ...edits, exposure: v })} />
              <Slider label={t('editor.contrast')} value={edits.contrast} min={-0.5} max={0.5} step={0.01} format={(v) => `${Math.round(v * 100)}`} onChange={(v) => setEdits({ ...edits, contrast: v })} />
              <Slider label={t('editor.saturation')} value={edits.saturation} min={-1} max={1} step={0.01} format={(v) => `${Math.round(v * 100)}`} onChange={(v) => setEdits({ ...edits, saturation: v })} />
            </div>
            <div className="col">
              {dirty && <span className="badge warn">{t('editor.unsaved')}</span>}
              <div className="row">
                <button className="btn grow" onClick={() => setEdits(DEFAULT_EDITS)}>{t('editor.resetEdits')}</button>
                <button className="btn primary grow" disabled={!dirty} onClick={() => save()} data-testid="save-edits">{t('editor.saveEdits')}</button>
              </div>
              <button className="btn" onClick={() => openExport([project.id])}><Icon name="export" />{t('lib.export')}</button>
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
