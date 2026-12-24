import { useContext, useEffect, useState } from 'react';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { api, formatBytes, formatDate, formatGps, mp, url } from '../api';
import { Icon } from '../components/icons';
import { ProjectCard } from '../components/PanoCard';
import { Empty, Modal, Seg } from '../components/ui';
import { LangContext, useT } from '../i18n';
import { useStore } from '../store';
import type { LibraryQuery, Project } from '../types';

export default function Library() {
  const t = useT();
  const { libraryVersion, bumpLibrary, openEditor, openExport, toast } = useStore();
  const [q, setQ] = useState<LibraryQuery>({ search: '', kind: 'all', gps: 'all', sort: 'date-desc' });
  const [items, setItems] = useState<Project[] | null>(null);
  const [detail, setDetail] = useState<Project | null>(null);
  const [renaming, setRenaming] = useState<Project | null>(null);
  const [deleting, setDeleting] = useState<Project | null>(null);
  const [name, setName] = useState('');

  useEffect(() => {
    const h = setTimeout(() => api.libraryList(q).then(setItems).catch((e) => toast(String(e), 'err')), 120);
    return () => clearTimeout(h);
  }, [q, libraryVersion, toast]);

  const doRename = async () => {
    if (!renaming) return;
    try { const p = await api.libraryRename(renaming.id, name); setRenaming(null); if (detail?.id === p.id) setDetail(p); bumpLibrary(); }
    catch (e) { toast(String(e), 'err'); }
  };
  const doDelete = async () => {
    if (!deleting) return;
    try { await api.libraryDelete(deleting.id); setDeleting(null); setDetail(null); bumpLibrary(); }
    catch (e) { toast(String(e), 'err'); }
  };

  return (
    <div className="page" data-testid="page-library">
      <div className="page-head"><div><h1>{t('nav.library')}</h1><p>{t('lib.count', { n: items?.length ?? 0 })}</p></div></div>
      <div className="filters">
        <div className="row grow" style={{ position: 'relative', maxWidth: 380 }}>
          <input className="input grow" placeholder={t('lib.search')} value={q.search} onChange={(e) => setQ({ ...q, search: e.target.value })} style={{ paddingLeft: 32 }} data-testid="library-search" />
          <span style={{ position: 'absolute', left: 10, top: 8, color: 'var(--text-3)' }}><Icon name="search" size={16} /></span>
        </div>
        <Seg value={q.kind ?? 'all'} onChange={(kind) => setQ({ ...q, kind })} options={[{ value: 'all', label: t('lib.all') }, { value: 'imported', label: t('lib.imported') }, { value: 'stitched', label: t('lib.stitched') }]} />
        <select className="input" value={q.gps} onChange={(e) => setQ({ ...q, gps: e.target.value as any })}>
          <option value="all">{t('lib.gpsAll')}</option><option value="with">{t('lib.gpsWith')}</option><option value="without">{t('lib.gpsWithout')}</option>
        </select>
        <select className="input" value={q.sort} onChange={(e) => setQ({ ...q, sort: e.target.value })}>
          <option value="date-desc">{t('lib.sortDate')}</option><option value="date-asc">{t('lib.sortDateAsc')}</option><option value="created">{t('lib.sortCreated')}</option>
          <option value="name">{t('lib.sortName')}</option><option value="size">{t('lib.sortSize')}</option><option value="resolution">{t('lib.sortRes')}</option>
        </select>
      </div>
      {items && items.length === 0 && <Empty icon="library">{q.search || q.kind !== 'all' || q.gps !== 'all' ? t('lib.empty') : t('lib.emptyAll')}</Empty>}
      <div className="thumbs">{items?.map((p) => <ProjectCard key={p.id} p={p} onClick={() => setDetail(p)} selected={detail?.id === p.id} />)}</div>

      {detail && <Detail p={detail} onClose={() => setDetail(null)} onOpen={() => openEditor(detail.id)} onExport={() => openExport([detail.id])}
        onRename={() => { setName(detail.name); setRenaming(detail); }} onDelete={() => setDeleting(detail)} />}

      {renaming && (
        <Modal title={t('common.rename')} onClose={() => setRenaming(null)} actions={<><button className="btn" onClick={() => setRenaming(null)}>{t('common.cancel')}</button><button className="btn primary" onClick={doRename} disabled={!name.trim()}>{t('common.save')}</button></>}>
          <div className="field"><label>{t('lib.renamePrompt')}</label><input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && doRename()} maxLength={200} /></div>
        </Modal>
      )}
      {deleting && (
        <Modal title={t('lib.deleteTitle', { name: deleting.name })} onClose={() => setDeleting(null)} actions={<><button className="btn" onClick={() => setDeleting(null)}>{t('common.cancel')}</button><button className="btn danger" onClick={doDelete} data-testid="confirm-delete">{t('common.delete')}</button></>}>
          <p className="muted">{t('lib.deleteBody')}</p>
        </Modal>
      )}
    </div>
  );
}

function Detail({ p, onClose, onOpen, onExport, onRename, onDelete }: { p: Project; onClose: () => void; onOpen: () => void; onExport: () => void; onRename: () => void; onDelete: () => void }) {
  const t = useT();
  const lang = useContext(LangContext);
  const reveal = async () => { try { await revealItemInDir(await api.libraryMasterPath(p.id)); } catch { /* */ } };
  const cropped = p.crop.cropW < p.crop.fullW || p.crop.cropH < p.crop.fullH;
  return (
    <aside className="detail" data-testid="library-detail">
      <div className="row" style={{ marginBottom: 14 }}><h2 className="grow" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{p.name}</h2><button className="icon-btn" onClick={onClose} aria-label={t('common.close')}><Icon name="x" /></button></div>
      <img src={url.project(p, p.previewFile)} alt="" />
      <div className="row wrap" style={{ margin: '14px 0' }}>
        <button className="btn primary" onClick={onOpen} data-testid="detail-open"><Icon name="eye" />{t('lib.openEditor')}</button>
        <button className="btn" onClick={onExport}><Icon name="export" />{t('lib.export')}</button>
      </div>
      <dl className="kv">
        <dt>{t('lib.kind')}</dt><dd>{t(p.kind === 'stitched' ? 'kind.stitched' : 'kind.imported')}</dd>
        <dt>{t('lib.captured')}</dt><dd>{formatDate(p.captureDate, lang)}</dd>
        <dt>{t('lib.created')}</dt><dd>{formatDate(p.createdAt, lang)}</dd>
        <dt>{t('lib.resolution')}</dt><dd>{mp(p.width, p.height)}</dd>
        <dt>{t('lib.size')}</dt><dd>{formatBytes(p.fileSize)} · {p.masterFormat.toUpperCase()}</dd>
        <dt>{t('lib.crop')}</dt><dd>{cropped ? `${p.crop.cropW}×${p.crop.cropH} / ${p.crop.fullW}×${p.crop.fullH}` : t('lib.full')}</dd>
        <dt>{t('lib.gps')}</dt><dd title={formatGps(p.gps)}>{formatGps(p.gps)}</dd>
        <dt>{t('lib.camera')}</dt><dd>{p.cameraModel ?? '—'}</dd>
        <dt>{t('lib.source')}</dt><dd title={p.sourcePath ?? ''}>{p.sourcePath?.split(/[\\/]/).slice(-2).join('/') ?? '—'}</dd>
        {p.stitchReport && <><dt>{t('stitch.alignment')}</dt><dd>{p.stitchReport.alignment.meanScore.toFixed(2)} · {p.stitchReport.images} {t('import.shots')}</dd></>}
      </dl>
      <div className="row wrap" style={{ marginTop: 18 }}>
        <button className="btn" onClick={onRename}><Icon name="edit" />{t('common.rename')}</button>
        <button className="btn" onClick={reveal}><Icon name="folder" />{t('common.reveal')}</button>
        <button className="btn danger" onClick={onDelete} data-testid="detail-delete"><Icon name="trash" />{t('common.delete')}</button>
      </div>
    </aside>
  );
}
