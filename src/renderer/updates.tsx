// Ricerca e installazione degli aggiornamenti da GitHub Releases (tauri-plugin-updater, pacchetti firmati).
import { createContext, ReactNode, useCallback, useContext, useEffect, useRef, useState } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';

export type UpdateState =
  | { k: 'idle' } | { k: 'checking' } | { k: 'none'; at: Date }
  | { k: 'available'; update: Update } | { k: 'installing'; update: Update; p: number }
  | { k: 'error'; msg: string };

interface Ctx { state: UpdateState; checkNow: () => Promise<void>; install: () => Promise<void> }
const UpdatesCtx = createContext<Ctx>(null as any);
export const useUpdates = () => useContext(UpdatesCtx);

/** Notifica di sistema; se l'utente l'ha negata restano l'avviso nella barra laterale e il messaggio nell'app. */
async function notify(title: string, body: string) {
  try {
    if (await isPermissionGranted() || await requestPermission() === 'granted') sendNotification({ title, body });
  } catch { /* notifiche non disponibili */ }
}

const DAY = 24 * 3600 * 1000;

export function UpdatesProvider({ children, autoCheck, onFound, notice }: { children: ReactNode; autoCheck: boolean | undefined; onFound: (version: string) => void; notice: (version: string) => { title: string; body: string } }) {
  const [state, setState] = useState<UpdateState>({ k: 'idle' });
  const notified = useRef('');

  const checkNow = useCallback(async () => {
    setState({ k: 'checking' });
    try {
      const u = await check();
      if (u) { setState({ k: 'available', update: u }); onFound(u.version); }
      else setState({ k: 'none', at: new Date() });
    } catch (e) { setState({ k: 'error', msg: String(e) }); }
  }, [onFound]);

  // solo se l'utente l'ha chiesto: qualche secondo dopo l'avvio e poi una volta al giorno; gli errori (es. offline) restano silenziosi
  useEffect(() => {
    if (!autoCheck) return;
    const run = async () => {
      try {
        const u = await check();
        if (!u || notified.current === u.version) return;
        notified.current = u.version;
        setState((s) => (s.k === 'installing' ? s : { k: 'available', update: u }));
        onFound(u.version);
        const n = notice(u.version);
        await notify(n.title, n.body);
      } catch { /* nessuna rete: si riproverà */ }
    };
    const t = setTimeout(run, 4000);
    const i = setInterval(run, DAY);
    return () => { clearTimeout(t); clearInterval(i); };
  }, [autoCheck, onFound, notice]);

  const install = useCallback(async () => {
    if (state.k !== 'available') return;
    const u = state.update;
    let total = 0, got = 0;
    setState({ k: 'installing', update: u, p: 0 });
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === 'Started') total = ev.data.contentLength ?? 0;
        if (ev.event === 'Progress') { got += ev.data.chunkLength; setState({ k: 'installing', update: u, p: total ? got / total : 0 }); }
      });
      await relaunch();
    } catch (e) { setState({ k: 'error', msg: String(e) }); }
  }, [state]);

  return <UpdatesCtx.Provider value={{ state, checkNow, install }}>{children}</UpdatesCtx.Provider>;
}
