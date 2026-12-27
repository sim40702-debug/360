import { useContext, useEffect, useState } from 'react';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { api, formatBytes, formatDate, formatGps, mp, url } from '../api';
import { Icon } from '../components/icons';
import { FolderDialog, FolderSelect, useFolders } from '../components/Folders';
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
  const folders = useFolders();
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [folderDialog, setFolderDialog] = useState<'new' | 'rename' | 'delete' | null>(null);
  const current = folders.find((f) => f.id === q.folder);
  const openFolder = (folder: number | null) => { setQ({ ...q, folder }); setChecked(new Set()); setDetail(null); };
  const move = async (ids: string[], folder: number | null) => {
    try {
      await api.libraryMove(ids, folder);
      setChecked(new Set());
      setDetail((d) => (d && ids.includes(d.id) ? { ...d, folderId: folder } : d));
      bumpLibrary();
      toast(t('folder.moved', { n: ids.length }), 'ok');
    } catch (e) { toast(String(e), 'err'); }
  };
  const deleteFolder = async () => {
    if (!current) return;
    try { await api.folderDelete(current.id); setFolderDialog(null); openFolder(null); bumpLibrary(); }
    catch (e) { toast(String(e), 'err'); }
  };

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
      <div className="folders" data-testid="folders">
        <button className={`folder${q.folder == null ? ' on' : ''}`} onClick={() => openFolder(null)}>{t('folder.all')}</button>
        {folders.length > 0 && <button className={`folder${q.folder === 0 ? ' on' : ''}`} onClick={() => openFolder(0)}>{t('folder.none')}</button>}
        {folders.map((f) => <button key={f.id} className={`folder${q.folder === f.id ? ' on' : ''}`} onClick={() => openFolder(f.id)} data-testid="folder"><Icon name="folder" size={15} /><span>{f.name}</span><em>{f.count}</em></button>)}
        <button className="folder add" onClick={() => setFolderDialog('new')} data-testid="folder-new">+ {t('folder.new')}</button>
        {current && <span className="row" style={{ marginLeft: 'auto' }}>
          <button className="icon-btn" onClick={() => setFolderDialog('rename')} title={t('folder.rename')} aria-label={t('folder.rename')} data-testid="folder-rename"><Icon name="edit" size={16} /></button>
          <button className="icon-btn" onClick={() => setFolderDialog('delete')} title={t('folder.delete')} aria-label={t('folder.delete')} data-testid="folder-delete"><Icon name="trash" size={16} /></button>
        </span>}
      </div>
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
      {items && items.length === 0 && <Empty icon="library">{q.search || q.kind !== 'all' || q.gps !== 'all' ? t('lib.empty') : q.folder != null ? t('folder.empty') : t('lib.emptyAll')}</Empty>}
      {checked.size > 0 && (
        <div className="row card select-bar" data-testid="select-bar">
          <b className="grow">{t('folder.selected', { n: checked.size })}</b>
          <FolderSelect value={null} placeholder={t('folder.moveTo')} onChange={(f) => move([...checked], f)} testid="bulk-move" />
          <button className="btn" onClick={() => setChecked(new Set())}>{t('common.cancel')}</button>
        </div>
      )}
      <div className="thumbs">{items?.map((p) => <ProjectCard key={p.id} p={p} onClick={() => setDetail(p)} selected={checked.has(p.id)}
        onCheck={() => setChecked((s) => { const n = new Set(s); n.has(p.id) ? n.delete(p.id) : n.add(p.id); return n; })} />)}</div>

      {detail && <Detail p={detail} onClose={() => setDetail(null)} onOpen={() => openEditor(detail.id)} onExport={() => openExport([detail.id])}
        onRename={() => { setName(detail.name); setRenaming(detail); }} onDelete={() => setDeleting(detail)} onMove={(f) => move([detail.id], f)} />}
      {folderDialog === 'new' && <FolderDialog onClose={() => setFolderDialog(null)} onDone={openFolder} />}
      {folderDialog === 'rename' && current && <FolderDialog folder={current} onClose={() => setFolderDialog(null)} />}
      {folderDialog === 'delete' && current && (
        <Modal title={t('folder.deleteTitle', { name: current.name })} onClose={() => setFolderDialog(null)} actions={<><button className="btn" onClick={() => setFolderDialog(null)}>{t('common.cancel')}</button><button className="btn danger" onClick={deleteFolder} data-testid="confirm-folder-delete">{t('common.delete')}</button></>}>
          <p className="muted">{t('folder.deleteBody')}</p>
        </Modal>
      )}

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

function Detail({ p, onClose, onOpen, onExport, onRename, onDelete, onMove }: { p: Project; onClose: () => void; onOpen: () => void; onExport: () => void; onRename: () => void; onDelete: () => void; onMove: (folder: number | null) => void }) {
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
        <dt>{t('folder.label')}</dt><dd><FolderSelect value={p.folderId ?? null} onChange={onMove} testid="detail-folder" /></dd>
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
