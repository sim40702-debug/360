import { useCallback, useEffect } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { listen } from '@tauri-apps/api/event';
import { api } from './api';
import { Icon } from './components/icons';
import { Modal, Progress } from './components/ui';
import { Key, LangContext, translate, useT } from './i18n';
import { Page, StoreProvider, useStore } from './store';
import Home from './pages/Home';
import Import from './pages/Import';
import Library from './pages/Library';
import Editor from './pages/Editor';
import Stitch from './pages/Stitch';
import Export from './pages/Export';
import SettingsPage from './pages/Settings';
import { UpdatesProvider, useUpdates } from './updates';

const NAV: { page: Page; icon: string; key: Key }[] = [
  { page: 'home', icon: 'home', key: 'nav.home' },
  { page: 'import', icon: 'import', key: 'nav.import' },
  { page: 'library', icon: 'library', key: 'nav.library' },
  { page: 'editor', icon: 'editor', key: 'nav.editor' },
  { page: 'stitch', icon: 'stitch', key: 'nav.stitch' },
  { page: 'export', icon: 'export', key: 'nav.export' },
  { page: 'settings', icon: 'settings', key: 'nav.settings' },
];

function Sidebar() {
  const { page, go, info } = useStore();
  const t = useT();
  return (
    <nav className="sidebar" aria-label="Menu principale">
      <div className="brand">
        <img src="./app-icon.png" alt="" />
        <div><b>Sphere Studio</b><span>v{info?.version ?? ''}</span></div>
      </div>
      {NAV.map((n, i) => (
        <button key={n.page} className={`nav-item${page === n.page ? ' active' : ''}`} onClick={() => go(n.page)} data-testid={`nav-${n.page}`} title={`${t(n.key)} (⌘${i + 1})`}>
          <Icon name={n.icon} />
          <span>{t(n.key)}</span>
          {n.page === 'library' && info ? <span className="nav-num">{info.projects}</span> : null}
        </button>
      ))}
      <UpdateBadge />
      <div className="sidebar-foot"><span className="dot" />{t('common.local')}</div>
    </nav>
  );
}

function UpdateBadge() {
  const { state } = useUpdates();
  const { go } = useStore();
  const t = useT();
  if (state.k !== 'available' && state.k !== 'installing') return null;
  return (
    <button className="update-badge" onClick={() => go('settings')} data-testid="update-badge">
      <Icon name="import" size={15} />
      <span>{t('settings.updateAvailable', { v: state.update.version })}</span>
    </button>
  );
}

function Jobs() {
  const { jobs } = useStore();
  const t = useT();
  if (!jobs.length) return null;
  return (
    <div className="jobs">
      {jobs.map((j) => {
        const sk = `stitch.stage.${j.stage}` as Key;
        const stage = t(sk) === sk ? j.stage : t(sk);
        return (
          <div className="job" key={j.id}>
            <div className="row">
              <b className="small">{j.label}</b>
              <button className="btn ghost small" style={{ height: 24, padding: '0 8px' }} onClick={() => api.jobCancel(j.id)}>{t('jobs.cancel')}</button>
            </div>
            <Progress value={j.progress} />
            <div className="row small faint" style={{ marginTop: 6, marginBottom: 0 }}><span>{stage}</span><span>{Math.round(j.progress * 100)}%</span></div>
          </div>
        );
      })}
    </div>
  );
}

function Toasts() {
  const { toasts } = useStore();
  return <div className="toasts" role="status">{toasts.map((t) => <div key={t.id} className={`toast ${t.kind}`}>{t.text}</div>)}</div>;
}

/** Al primo avvio: l'app si collega a Internet solo se l'utente dice di sì. */
function AskUpdates() {
  const { settings, saveSettings, toast } = useStore();
  const t = useT();
  const answer = (checkUpdatesOnStart: boolean) => { saveSettings({ ...settings!, checkUpdatesOnStart, onboardingDone: true }).catch((e) => toast(String(e), 'err')); };
  return (
    <Modal title={t('ask.title')} onClose={() => answer(false)} actions={<>
      <button className="btn" onClick={() => answer(false)} data-testid="ask-no">{t('ask.no')}</button>
      <button className="btn primary" onClick={() => answer(true)} data-testid="ask-yes">{t('ask.yes')}</button>
    </>}>
      <p className="muted">{t('ask.text')}</p>
    </Modal>
  );
}

function Shell() {
  const store = useStore();
  const { page, go, setPendingPaths, settings } = store;

  useEffect(() => {
    // file trascinati sulla finestra o aperti con l'app (associazione file / Finder)
    const un1 = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === 'drop' && e.payload.paths.length) { setPendingPaths(e.payload.paths); go('import'); }
    });
    const un2 = listen<string[]>('open-files', (e) => { if (e.payload.length) { setPendingPaths(e.payload); go('import'); } });
    api.takePendingOpen().then((p) => { if (p.length) { setPendingPaths(p); go('import'); } });
    const keys = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key >= '1' && e.key <= '7') { e.preventDefault(); go(NAV[Number(e.key) - 1].page); }
    };
    window.addEventListener('keydown', keys);
    return () => { un1.then((f) => f()); un2.then((f) => f()); window.removeEventListener('keydown', keys); };
  }, [go, setPendingPaths]);

  useEffect(() => { document.documentElement.lang = settings?.language ?? 'it'; }, [settings?.language]);

  const onFound = useCallback((v: string) => store.toast(translate(settings?.language ?? 'it', 'settings.updateAvailable', { v }), 'ok'), [store.toast, settings?.language]);
  const notice = useCallback((v: string) => ({ title: translate(settings?.language ?? 'it', 'notify.title', { v }), body: translate(settings?.language ?? 'it', 'notify.body') }), [settings?.language]);
  if (!settings) return null;
  return (
    <UpdatesProvider autoCheck={settings.checkUpdatesOnStart} onFound={onFound} notice={notice}>
    <LangContext.Provider value={settings.language}>
      <div className="app">
        <Sidebar />
        <main className="main">
          {page === 'home' && <Home />}
          {page === 'import' && <Import />}
          {page === 'library' && <Library />}
          {page === 'editor' && <Editor />}
          {page === 'stitch' && <Stitch />}
          {page === 'export' && <Export />}
          {page === 'settings' && <SettingsPage />}
          <Jobs />
          <Toasts />
          {!settings.onboardingDone && <AskUpdates />}
        </main>
      </div>
    </LangContext.Provider>
    </UpdatesProvider>
  );
}

export default function App() {
  return <StoreProvider><Shell /></StoreProvider>;
}
