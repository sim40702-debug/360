import { useEffect, useState } from 'react';
import { api, formatBytes, formatDate, url } from '../api';
import { useT, LangContext } from '../i18n';
import { useContext } from 'react';
import type { Project } from '../types';
import { Icon } from './icons';

export function ProjectCard({ p, onClick, selected, onCheck }: { p: Project; onClick: () => void; selected?: boolean; onCheck?: () => void }) {
  const t = useT();
  const lang = useContext(LangContext);
  return (
    <div className={`pano-card${selected ? ' selected' : ''}`} onClick={onClick} data-testid="project-card">
      <div className="img" style={{ backgroundImage: `url("${url.project(p, p.thumbFile)}")` }} />
      <span className="badge">{t(p.kind === 'stitched' ? 'kind.stitched' : 'kind.imported')}</span>
      {onCheck && <span className="check" onClick={(e) => { e.stopPropagation(); onCheck(); }}>{selected && <Icon name="check" size={14} />}</span>}
      <div className="body">
        <div className="title">{p.name}</div>
        <div className="meta">
          <span>{formatDate(p.captureDate ?? p.createdAt, lang)}</span>
          <span>{p.width}×{p.height}</span>
          <span>{formatBytes(p.fileSize)}</span>
          {p.gps && <span title={`${p.gps.lat.toFixed(5)}, ${p.gps.lon.toFixed(5)}`}><Icon name="pin" size={11} /> GPS</span>}
        </div>
      </div>
    </div>
  );
}

/** Miniatura di un file non ancora importato (generata in cache dal backend). */
export function FileThumb({ path, className = 'mini-thumb', title }: { path: string; className?: string; title?: string }) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    api.thumbnail(path).then((n) => alive && setSrc(url.cache(n))).catch(() => {});
    return () => { alive = false; };
  }, [path]);
  return <div className={className} title={title} style={src ? { backgroundImage: `url("${src}")` } : undefined} />;
}
