import { useEffect, useState } from 'react';
import { api } from '../api';
import { Icon } from '../components/icons';
import { ProjectCard } from '../components/PanoCard';
import { useT } from '../i18n';
import { useStore } from '../store';
import type { Project } from '../types';

export default function Home() {
  const t = useT();
  const { go, openEditor, info, libraryVersion } = useStore();
  const [recent, setRecent] = useState<Project[]>([]);
  useEffect(() => { api.libraryList({ sort: 'created' }).then((l) => setRecent(l.slice(0, 6))); }, [libraryVersion]);
  return (
    <div className="page" data-testid="page-home">
      <div className="hero">
        <h1>{t('home.title')}</h1>
        <p>{t('home.subtitle')}</p>
        <p className="small faint" style={{ marginTop: 14 }}>{t('common.offline')}</p>
        <svg className="globe" viewBox="0 0 100 100" fill="none" stroke="rgba(124,192,255,.55)" strokeWidth="1.2">
          <circle cx="50" cy="50" r="44" />
          <ellipse cx="50" cy="50" rx="18" ry="44" /><ellipse cx="50" cy="50" rx="34" ry="44" />
          <path d="M6 50h88M12 30h76M12 70h76" />
          <circle cx="50" cy="50" r="44" stroke="rgba(60,207,145,.5)" strokeDasharray="2 5" transform="rotate(-20 50 50) scale(1 .35) translate(0 92)" />
        </svg>
      </div>
      <div className="grid cols-3">
        <div className="card action-card" onClick={() => go('import')} data-testid="home-import">
          <div className="ic"><Icon name="import" /></div><h3 style={{ margin: 0 }}>{t('home.import')}</h3><p className="muted small">{t('home.importDesc')}</p>
        </div>
        <div className="card action-card" onClick={() => go('stitch')}>
          <div className="ic"><Icon name="stitch" /></div><h3 style={{ margin: 0 }}>{t('home.stitch')}</h3><p className="muted small">{t('home.stitchDesc')}</p>
        </div>
        <div className="card action-card" onClick={() => go('library')}>
          <div className="ic"><Icon name="library" /></div><h3 style={{ margin: 0 }}>{t('home.library')}</h3><p className="muted small">{t('home.libraryDesc', { n: info?.projects ?? 0 })}</p>
        </div>
      </div>
      <div className="section">
        <div className="section-head"><h2>{t('home.recent')}</h2></div>
        {recent.length ? (
          <div className="thumbs">{recent.map((p) => <ProjectCard key={p.id} p={p} onClick={() => openEditor(p.id)} />)}</div>
        ) : (
          <div className="card muted">{t('home.empty')}</div>
        )}
      </div>
      <div className="section card row" style={{ alignItems: 'flex-start', gap: 14 }}>
        <div className="action-card" style={{ cursor: 'default' }}><div className="ic"><Icon name="drone" /></div></div>
        <div><h3 style={{ marginBottom: 4 }}>{t('home.tipTitle')}</h3><p className="muted">{t('home.tip')}</p></div>
      </div>
    </div>
  );
}
