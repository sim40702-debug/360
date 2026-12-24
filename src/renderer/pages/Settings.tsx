import { useEffect, useState } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { api, formatBytes } from '../api';
import { Icon } from '../components/icons';
import { Alert, Modal, Progress, Seg, Slider, Toggle } from '../components/ui';
import { useT } from '../i18n';
import { useStore } from '../store';
import type { Settings, UninstallPlan } from '../types';

export default function SettingsPage() {
  const t = useT();
  const { settings, saveSettings, info, toast, refreshInfo } = useStore();
  const [s, setS] = useState<Settings | null>(settings);
  useEffect(() => setS(settings), [settings]);
  if (!s || !info) return null;

  const set = async (patch: Partial<Settings>) => {
    const n = { ...s, ...patch };
    setS(n);
    try { await saveSettings(n); } catch (e) { toast(String(e), 'err'); }
  };

  return (
    <div className="page" data-testid="page-settings">
      <div className="page-head"><div><h1>{t('settings.title')}</h1><p>{t('settings.version', { v: info.version })} · {info.platform} {info.arch}</p></div></div>
      <div className="grid cols-2" style={{ alignItems: 'start' }}>
        <div className="col" style={{ gap: 16 }}>
          <div className="card col">
            <h3>{t('settings.general')}</h3>
            <div className="field"><label>{t('settings.language')}</label>
              <Seg value={s.language} onChange={(language) => set({ language })} options={[{ value: 'it', label: 'Italiano' }, { value: 'en', label: 'English' }]} /></div>
          </div>
          <div className="card col">
            <h3>{t('settings.stitching')}</h3>
            <div className="field"><label>{t('settings.defaultRes')}</label>
              <Seg value={s.stitchWidth} onChange={(stitchWidth) => set({ stitchWidth })} options={[4096, 8192, 12288, 16384].map((w) => ({ value: w, label: `${w / 1024}K` }))} /></div>
            <Slider label={t('settings.blend')} value={s.blendSharpness} min={1} max={8} step={0.5} onChange={(v) => setS({ ...s, blendSharpness: v })} onCommit={() => set({})} />
            <Slider label={t('settings.quality')} value={s.jpegQuality} min={70} max={100} step={1} onChange={(v) => setS({ ...s, jpegQuality: v })} onCommit={() => set({})} />
          </div>
          <div className="card col">
            <h3>{t('settings.viewer')}</h3>
            <Slider label={t('settings.sensitivity')} value={s.viewerSensitivity} min={0.25} max={3} step={0.05} format={(v) => `${v.toFixed(2)}×`} onChange={(v) => setS({ ...s, viewerSensitivity: v })} onCommit={() => set({})} />
            <Slider label={t('settings.autoSpeed')} value={s.autoRotateSpeed} min={1} max={40} step={1} onChange={(v) => setS({ ...s, autoRotateSpeed: v })} onCommit={() => set({})} />
            <Toggle checked={s.invertDrag} onChange={(invertDrag) => set({ invertDrag })} label={t('settings.invert')} />
          </div>
          <div className="card col">
            <h3>{t('settings.performance')}</h3>
            <div className="field"><label>{t('settings.threads')}</label>
              <select className="input" value={s.maxThreads} onChange={(e) => set({ maxThreads: Number(e.target.value) })}>
                <option value={0}>{t('settings.threadsAuto', { n: navigator.hardwareConcurrency || info.threads })}</option>
                {[1, 2, 4, 6, 8, 12, 16].filter((n) => n <= (navigator.hardwareConcurrency || 16)).map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
              <span className="small faint">{t('settings.restart')}</span>
            </div>
          </div>
        </div>
        <div className="col" style={{ gap: 16 }}>
          <div className="card col">
            <h3>{t('settings.storage')}</h3>
            <div className="field"><label>{t('settings.library')}</label>
              <div className="row"><code className="small grow" style={{ wordBreak: 'break-all' }}>{info.libraryPath}</code><button className="btn" onClick={() => revealItemInDir(info.libraryPath)}><Icon name="folder" /></button></div></div>
            <div className="row"><span className="grow">{t('settings.cache')}</span>
              <button className="btn" onClick={async () => { const n = await api.clearCache(); toast(t('settings.cleared', { size: formatBytes(n) }), 'ok'); refreshInfo(); }}>{t('settings.clearCache')}</button></div>
          </div>
          <div className="card col">
            <h3>{t('settings.privacy')}</h3>
            <p className="muted">{t('settings.privacyText')}</p>
          </div>
          <Updates version={info.version} />
          <div className="card col">
            <h3>{t('settings.about')}</h3>
            <dl className="kv">
              <dt>DJI Sphere Studio</dt><dd>{info.version}</dd>
              <dt>{t('settings.ffmpeg')}</dt><dd>{info.ffmpeg.available ? `${t('settings.available')}${info.ffmpeg.h265 ? ' · H.264/H.265' : ' · H.264'}` : t('settings.unavailable')}</dd>
              <dt>CPU</dt><dd>{info.threads} thread</dd>
            </dl>
            <p className="small faint">{t('settings.disclaimer')}</p>
          </div>
          <Uninstall projects={info.projects} />
        </div>
      </div>
    </div>
  );
}

function Updates({ version }: { version: string }) {
  const t = useT();
  const [state, setState] = useState<{ k: 'idle' | 'checking' | 'none' | 'available' | 'installing' | 'error'; update?: Update; msg?: string; p?: number }>({ k: 'idle' });
  const doCheck = async () => {
    setState({ k: 'checking' });
    try {
      const u = await check();
      setState(u ? { k: 'available', update: u } : { k: 'none' });
    } catch (e) { setState({ k: 'error', msg: String(e) }); }
  };
  const install = async () => {
    const u = state.update!;
    let total = 0, got = 0;
    setState({ k: 'installing', update: u, p: 0 });
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === 'Started') total = ev.data.contentLength ?? 0;
        if (ev.event === 'Progress') { got += ev.data.chunkLength; setState({ k: 'installing', update: u, p: total ? got / total : 0 }); }
      });
      await relaunch();
    } catch (e) { setState({ k: 'error', msg: String(e) }); }
  };
  return (
    <div className="card col">
      <h3>{t('settings.updates')}</h3>
      <div className="row"><span className="grow">{t('settings.version', { v: version })}</span>
        <button className="btn" onClick={doCheck} disabled={state.k === 'checking' || state.k === 'installing'}>{state.k === 'checking' ? t('settings.checking') : t('settings.checkUpdates')}</button></div>
      {state.k === 'none' && <Alert kind="ok">{t('settings.upToDate')}</Alert>}
      {state.k === 'error' && <Alert kind="warn">{t('settings.updateError', { e: state.msg ?? '' })}</Alert>}
      {state.k === 'available' && state.update && (
        <div className="col">
          <Alert kind="ok">{t('settings.updateAvailable', { v: state.update.version })}</Alert>
          {state.update.body && <p className="small muted" style={{ whiteSpace: 'pre-wrap' }}>{state.update.body}</p>}
          <button className="btn primary" onClick={install}>{t('settings.install')}</button>
        </div>
      )}
      {state.k === 'installing' && <><span className="small">{t('settings.installing')}</span><Progress value={state.p ?? 0} indeterminate={!state.p} /></>}
    </div>
  );
}

function Uninstall({ projects }: { projects: number }) {
  const t = useT();
  const { toast, jobs } = useStore();
  const [plan, setPlan] = useState<UninstallPlan | null>(null);
  const [open, setOpen] = useState(false);
  const [step, setStep] = useState<1 | 2>(1);
  const [removeLib, setRemoveLib] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => { api.uninstallPlan().then(setPlan).catch(() => {}); }, []);

  const run = async () => {
    setBusy(true);
    try { await api.uninstallRun(removeLib); }
    catch (e) { setBusy(false); toast(String(e), 'err'); }
  };
  const how = plan?.method === 'mac-trash' ? t('un.mac') : plan?.method === 'nsis' ? t('un.win') : plan?.method === 'portable' ? t('un.portable') : '';

  return (
    <div className="card col" style={{ borderColor: '#4a2428' }}>
      <h3>{t('un.section')}</h3>
      <p className="muted small">{t('un.desc')}</p>
      {plan && !plan.supported && <Alert kind="warn">{t('un.notAvailable')}{plan.reason ? `: ${plan.reason}` : ''}</Alert>}
      <button className="btn danger" disabled={!plan?.supported || jobs.length > 0} onClick={() => { setStep(1); setRemoveLib(false); setOpen(true); }} data-testid="uninstall"><Icon name="trash" />{t('un.button')}</button>
      {open && plan && (
        <Modal title={t('un.title')} onClose={() => !busy && setOpen(false)} actions={
          <>
            <button className="btn" onClick={() => setOpen(false)} disabled={busy}>{t('common.cancel')}</button>
            {step === 1
              ? <button className="btn danger" onClick={() => setStep(2)} data-testid="uninstall-next">{t('un.confirm')}</button>
              : <button className="btn danger" onClick={run} disabled={busy} data-testid="uninstall-confirm">{busy ? t('un.running') : t('un.confirm')}</button>}
          </>
        }>
          {step === 1 ? (
            <div className="col">
              <p>{t('un.willRemove')}</p>
              <ul className="muted small" style={{ margin: 0, paddingLeft: 18 }}>
                <li>{t('un.app')}{plan.appPath ? <> — <code>{plan.appPath}</code></> : null}</li>
                <li>{t('un.data')} ({plan.dataPaths.length})</li>
              </ul>
              <p className="small faint">{how}</p>
              <Toggle checked={removeLib} onChange={setRemoveLib} label={t('un.library', { n: projects })} />
              {!removeLib && <p className="small faint" style={{ wordBreak: 'break-all' }}>{t('un.libraryKept', { path: plan.libraryPath })}</p>}
              <p className="small faint">{t('un.originals')}</p>
            </div>
          ) : (
            <Alert kind="err">{t('un.confirm2')}</Alert>
          )}
        </Modal>
      )}
    </div>
  );
}
