import { useEffect, useMemo, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { api, url, waitJob } from '../api';
import { CoverageMap } from '../components/CoverageMap';
import { Icon } from '../components/icons';
import { FileThumb } from '../components/PanoCard';
import { Alert, Progress, Seg, Slider, Toggle } from '../components/ui';
import { Key, useT } from '../i18n';
import { useStore } from '../store';
import type { Coverage, Footprint, Project, ScanResult, SphereGroup, StitchOptions, StitchReport } from '../types';

interface Result { report: StitchReport; project: Project | null; preview: string | null }

export default function Stitch() {
  const t = useT();
  const { stitchGroup, openStitch, settings, toast, bumpLibrary, openEditor } = useStore();
  const [choices, setChoices] = useState<SphereGroup[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const group = stitchGroup;
  const files = useMemo(() => group?.files.map((f) => f.path) ?? [], [group]);
  const defaultName = useMemo(() => {
    if (!group) return '';
    const d = group.captureDate ? new Date(group.captureDate) : null;
    const folder = group.folder.split(/[\\/]/).pop() ?? 'Sphere';
    return d && !isNaN(d.getTime()) ? `Sphere ${d.toLocaleDateString('it-IT')} ${d.toLocaleTimeString('it-IT', { hour: '2-digit', minute: '2-digit' })}` : `Sphere ${folder}`;
  }, [group]);
  const [opts, setOpts] = useState<StitchOptions>({ name: '', outputWidth: settings?.stitchWidth ?? 8192, refine: true, exposureCompensation: true, fillSky: true, blendSharpness: settings?.blendSharpness ?? 3, force: false, focal35Override: null });
  const [check, setCheck] = useState<{ coverage: Coverage; footprints: Footprint[] } | null>(null);
  const [run, setRun] = useState<{ p: number; stage: string; id: string; preview: boolean } | null>(null);
  const [result, setResult] = useState<Result | null>(null);
  const [previewImg, setPreviewImg] = useState<string | null>(null);
  const [hover, setHover] = useState<string | null>(null);

  useEffect(() => { setOpts((o) => ({ ...o, name: defaultName, force: false })); setResult(null); setPreviewImg(null); }, [defaultName]);
  useEffect(() => {
    if (!files.length) { setCheck(null); return; }
    api.stitchCheck(files, opts).then(setCheck).catch((e) => toast(String(e), 'err'));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [files, opts.focal35Override]);

  const chooseFolder = async () => {
    const dir = await open({ directory: true });
    if (!dir || Array.isArray(dir)) return;
    setScanning(true);
    try {
      const id = await api.scanStart([dir]);
      const ev = await waitJob(id);
      if (ev.state !== 'done') { toast(ev.error ?? t('common.error'), 'err'); return; }
      const r = ev.result as ScanResult;
      if (!r.groups.length) toast(r.others.length || r.panoramas.length ? t('import.othersHint') : t('import.nothing'), 'err');
      else if (r.groups.length === 1) openStitch(r.groups[0]);
      else setChoices(r.groups);
    } finally { setScanning(false); }
  };

  const start = async (preview: boolean, force = opts.force) => {
    if (!group) return;
    setResult(null);
    const o = { ...opts, force, name: opts.name.trim() || defaultName };
    const id = await api.stitchStart(files, o, preview);
    setRun({ p: 0, stage: 'verifica', id, preview });
    const ev = await waitJob(id, (e) => setRun({ p: e.progress, stage: e.stage, id, preview }));
    setRun(null);
    if (ev.state === 'cancelled') { toast(t('stitch.cancelled')); return; }
    if (ev.state === 'error') { toast(ev.error ?? t('common.error'), 'err'); return; }
    const r = ev.result as Result;
    if (preview) { setPreviewImg(r.preview ? url.cache(r.preview) : null); setResult({ ...r, project: null }); return; }
    setResult(r);
    if (r.project) { bumpLibrary(); toast(t(r.report.status === 'success' ? 'stitch.success' : 'stitch.warning'), 'ok'); }
  };

  const stageLabel = (s: string) => { const k = `stitch.stage.${s}` as Key; const v = t(k); return v === k ? s : v; };

  if (!group) {
    return (
      <div className="page" data-testid="page-stitch">
        <div className="page-head"><div><h1>{t('stitch.title')}</h1><p>{t('stitch.chooseHint')}</p></div></div>
        {choices ? (
          <div className="col">
            <h2>{t('stitch.pickGroup')}</h2>
            {choices.map((g) => (
              <div key={g.id} className="card row" style={{ cursor: 'pointer' }} onClick={() => { setChoices(null); openStitch(g); }}>
                <FileThumb path={g.files[0].path} />
                <div className="grow"><b>{g.folder.split(/[\\/]/).slice(-2).join('/')}</b><div className="small faint">{g.files.length} {t('import.shots')}</div></div>
                <span className={`badge ${g.coverage.complete ? 'ok' : 'err'}`}>{g.coverage.complete ? t('import.complete') : t('import.incomplete')}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="drop">
            <div className="ic"><Icon name="stitch" /></div>
            <h2>{t('stitch.choose')}</h2>
            <p className="muted">DCIM/PANORAMA/100_XXXX</p>
            <div className="row" style={{ justifyContent: 'center', marginTop: 18 }}>
              <button className="btn primary big" onClick={chooseFolder} disabled={scanning}><Icon name="folder" />{scanning ? t('common.loading') : t('import.folder')}</button>
            </div>
          </div>
        )}
      </div>
    );
  }

  const cov = check?.coverage ?? group.coverage;
  const report = result?.report;
  return (
    <div className="page" data-testid="page-stitch">
      <div className="page-head">
        <div><h1>{t('stitch.title')}</h1><p>{group.folder}</p></div>
        <button className="btn" onClick={() => openStitch(null)} disabled={!!run}>{t('stitch.another')}</button>
      </div>

      <div className="grid" style={{ gridTemplateColumns: 'minmax(0, 1.6fr) minmax(300px, 1fr)', alignItems: 'start' }}>
        <div className="col" style={{ gap: 16 }}>
          <div className="card">
            <div className="row" style={{ marginBottom: 10 }}><h3 style={{ margin: 0 }} className="grow">{t('stitch.coverage')}</h3>
              <span className={`badge ${cov.complete ? 'ok' : 'err'}`}>{cov.complete ? t('import.complete') : t('import.incomplete')}</span></div>
            {previewImg && !run ? <img className="result-img" src={previewImg} alt="" /> : <CoverageMap footprints={check?.footprints ?? group.footprints} coverage={cov} highlight={hover} />}
            <div className="legend">
              <span>{t('stitch.covered')}: {(cov.covered * 100).toFixed(1)}%</span>
              {cov.skyFillFrom != null && <span><i style={{ background: 'rgba(124,192,255,.35)' }} />{t('stitch.skyFrom', { deg: cov.skyFillFrom.toFixed(0) })}</span>}
              {cov.gaps.length > 0 && <span style={{ color: 'var(--err)' }}><i style={{ border: '2px dashed var(--err)' }} />{t('stitch.gaps')}: {cov.gaps.length}</span>}
            </div>
            <div style={{ marginTop: 12 }}>
              {cov.missingMetadata.length > 0 ? <Alert kind="err">{t('stitch.missingMeta')}: {cov.missingMetadata.slice(0, 5).join(', ')}{cov.missingMetadata.length > 5 ? '…' : ''}</Alert>
                : cov.complete ? <Alert kind="ok">{t('stitch.completeMsg')}</Alert> : <Alert kind="err">{t('stitch.incompleteMsg')}</Alert>}
            </div>
          </div>

          <div className="card">
            <h3>{t('stitch.set')} · {group.files.length} {t('import.shots')}</h3>
            <div className="strip" style={{ flexWrap: 'wrap' }}>
              {group.files.map((f) => <div key={f.path} onMouseEnter={() => setHover(f.path)} onMouseLeave={() => setHover(null)}><FileThumb path={f.path} title={`${f.name} · yaw ${f.gimbal?.yaw.toFixed(1)}° pitch ${f.gimbal?.pitch.toFixed(1)}°`} /></div>)}
            </div>
          </div>

          {run && (
            <div className="card" data-testid="stitch-progress">
              <div className="row" style={{ marginBottom: 10 }}><b className="grow">{run.preview ? t('stitch.preview') : t('stitch.running')} · {stageLabel(run.stage)}</b><span className="faint">{Math.round(run.p * 100)}%</span>
                <button className="btn ghost" onClick={() => api.jobCancel(run.id)}>{t('common.cancel')}</button></div>
              <Progress value={run.p} />
            </div>
          )}

          {report && !run && <ReportCard r={report} project={result?.project ?? null} isPreview={!result?.project && !!previewImg} onOpen={(id) => openEditor(id)} onForce={() => start(false, true)} />}
        </div>

        <div className="card col" style={{ gap: 14 }}>
          <h3 style={{ margin: 0 }}>{t('stitch.options')}</h3>
          <div className="field"><label>{t('stitch.name')}</label><input className="input" value={opts.name} onChange={(e) => setOpts({ ...opts, name: e.target.value })} maxLength={200} /></div>
          <div className="field"><label>{t('stitch.resolution')}</label>
            <Seg value={opts.outputWidth} onChange={(w) => setOpts({ ...opts, outputWidth: w })} options={[4096, 8192, 12288, 16384].map((w) => ({ value: w, label: `${w / 1024}K` }))} />
            <span className="small faint">{opts.outputWidth}×{opts.outputWidth / 2} · {((opts.outputWidth * opts.outputWidth / 2) / 1e6).toFixed(0)} MP</span>
          </div>
          <Toggle checked={opts.refine} onChange={(v) => setOpts({ ...opts, refine: v })} label={t('stitch.refine')} hint={t('stitch.refineHint')} />
          <Toggle checked={opts.exposureCompensation} onChange={(v) => setOpts({ ...opts, exposureCompensation: v })} label={t('stitch.exposure')} />
          <Toggle checked={opts.fillSky} onChange={(v) => setOpts({ ...opts, fillSky: v })} label={t('stitch.sky')} />
          <Slider label={t('stitch.sharp')} value={opts.blendSharpness} min={1} max={8} step={0.5} onChange={(v) => setOpts({ ...opts, blendSharpness: v })} format={(v) => `${v <= 2 ? t('stitch.soft') : v >= 6 ? t('stitch.crisp') : ''} ${v}`} />
          <div className="field"><label>{t('stitch.focal')}</label>
            <input className="input" type="number" min={10} max={200} step={0.5} placeholder={t('stitch.focalAuto')} value={opts.focal35Override ?? ''} onChange={(e) => setOpts({ ...opts, focal35Override: e.target.value ? Number(e.target.value) : null })} />
          </div>
          <div className="col" style={{ marginTop: 6 }}>
            <button className="btn primary big" disabled={!!run || (!cov.complete && !opts.force) || cov.missingMetadata.length > 0} onClick={() => start(false)} data-testid="stitch-start"><Icon name="stitch" />{t('stitch.start')}</button>
            <button className="btn" disabled={!!run || cov.missingMetadata.length > 0} onClick={() => start(true)} data-testid="stitch-preview"><Icon name="eye" />{t('stitch.preview')}</button>
            {!cov.complete && cov.missingMetadata.length === 0 && <Toggle checked={opts.force} onChange={(v) => setOpts({ ...opts, force: v })} label={t('stitch.force')} hint={t('stitch.incompleteMsg')} />}
          </div>
        </div>
      </div>
    </div>
  );
}

function ReportCard({ r, project, isPreview, onOpen, onForce }: { r: StitchReport; project: Project | null; isPreview: boolean; onOpen: (id: string) => void; onForce: () => void }) {
  const t = useT();
  const kind = r.status === 'success' ? 'ok' : r.status === 'warning' ? 'warn' : 'err';
  const title = r.status === 'success' ? t('stitch.success') : r.status === 'warning' ? t('stitch.warning') : t('stitch.failed');
  const [showPoses, setShowPoses] = useState(false);
  return (
    <div className="card" data-testid="stitch-report">
      <div className="row" style={{ marginBottom: 12 }}>
        <h3 style={{ margin: 0 }} className="grow">{isPreview ? t('stitch.preview') : title}</h3>
        <span className={`badge ${kind}`}>{r.status}</span>
      </div>
      {project && <img className="result-img" src={url.project(project, project.previewFile)} alt="" style={{ marginBottom: 12 }} />}
      {r.ok && (
        <div className="stats" style={{ marginBottom: 12 }}>
          <div className="stat"><b>{r.alignment.meanScore.toFixed(2)}</b><span>{t('stitch.alignment')}</span></div>
          <div className="stat"><b>{r.alignment.meanAdjustDeg.toFixed(2)}°</b><span>{t('stitch.adjusted')}</span></div>
          <div className="stat"><b>{(r.coverage.covered * 100).toFixed(1)}%</b><span>{t('stitch.covered')}</span></div>
          <div className="stat"><b>{(r.durationMs / 1000).toFixed(1)} s</b><span>{t('stitch.duration')}</span></div>
        </div>
      )}
      <div className="col">
        {r.errors.map((e, i) => <Alert key={i} kind="err">{e}</Alert>)}
        {r.warnings.map((w, i) => <Alert key={i} kind="warn">{w}</Alert>)}
      </div>
      <div className="row" style={{ marginTop: 14 }}>
        {project && <button className="btn primary" onClick={() => onOpen(project.id)} data-testid="stitch-open-editor"><Icon name="editor" />{t('stitch.openEditor')}</button>}
        {!r.ok && !r.coverage.complete && r.coverage.missingMetadata.length === 0 && <button className="btn" onClick={onForce}>{t('stitch.force')}</button>}
        {r.poses.length > 0 && <button className="btn ghost" onClick={() => setShowPoses(!showPoses)}>{showPoses ? '▾' : '▸'} {r.poses.length} pose</button>}
      </div>
      {showPoses && (
        <table className="poses" style={{ marginTop: 10 }}>
          <thead><tr><th>File</th><th>Yaw</th><th>Pitch</th><th>Roll</th><th>Score</th><th>Gain</th></tr></thead>
          <tbody>{r.poses.map((p) => <tr key={p.file}><td>{p.file.split(/[\\/]/).pop()}</td><td>{p.yaw.toFixed(2)}</td><td>{p.pitch.toFixed(2)}</td><td>{p.roll.toFixed(2)}</td><td>{p.score?.toFixed(2) ?? '—'}</td><td>{p.gain.map((g) => g.toFixed(2)).join(' ')}</td></tr>)}</tbody>
        </table>
      )}
    </div>
  );
}
