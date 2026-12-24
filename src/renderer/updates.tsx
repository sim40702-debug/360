// Ricerca e installazione degli aggiornamenti da GitHub Releases (tauri-plugin-updater, pacchetti firmati).
import { createContext, ReactNode, useCallback, useContext, useEffect, useRef, useState } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';

export type UpdateState =
  | { k: 'idle' } | { k: 'checking' } | { k: 'none'; at: Date }
  | { k: 'available'; update: Update } | { k: 'installing'; update: Update; p: number }
  | { k: 'error'; msg: string };

interface Ctx { state: UpdateState; checkNow: () => Promise<void>; install: () => Promise<void> }
const UpdatesCtx = createContext<Ctx>(null as any);
export const useUpdates = () => useContext(UpdatesCtx);

export function UpdatesProvider({ children, autoCheck, onFound }: { children: ReactNode; autoCheck: boolean | undefined; onFound: (version: string) => void }) {
  const [state, setState] = useState<UpdateState>({ k: 'idle' });
  const started = useRef(false);

  const checkNow = useCallback(async () => {
    setState({ k: 'checking' });
    try {
      const u = await check();
      if (u) { setState({ k: 'available', update: u }); onFound(u.version); }
      else setState({ k: 'none', at: new Date() });
    } catch (e) { setState({ k: 'error', msg: String(e) }); }
  }, [onFound]);

  // controllo automatico una sola volta, qualche secondo dopo l'avvio; gli errori (es. offline) restano silenziosi
  useEffect(() => {
    if (!autoCheck || started.current) return;
    started.current = true;
    const t = setTimeout(async () => {
      try {
        const u = await check();
        if (u) { setState({ k: 'available', update: u }); onFound(u.version); }
      } catch { /* nessuna rete: si riproverà al prossimo avvio */ }
    }, 4000);
    return () => clearTimeout(t);
  }, [autoCheck, onFound]);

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
