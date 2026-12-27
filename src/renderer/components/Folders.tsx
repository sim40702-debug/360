// Cartelle della libreria: elenco, scelta e creazione.
import { useEffect, useState } from 'react';
import { api } from '../api';
import { useT } from '../i18n';
import { useStore } from '../store';
import type { Folder } from '../types';
import { Modal } from './ui';

export function useFolders(): Folder[] {
  const { libraryVersion, toast } = useStore();
  const [folders, setFolders] = useState<Folder[]>([]);
  useEffect(() => { api.folderList().then(setFolders).catch((e) => toast(String(e), 'err')); }, [libraryVersion, toast]);
  return folders;
}

/** Finestra per creare una cartella o rinominarla (se `folder` è indicata). */
export function FolderDialog({ folder, onClose, onDone }: { folder?: Folder; onClose: () => void; onDone?: (id: number) => void }) {
  const t = useT();
  const { bumpLibrary, toast } = useStore();
  const [name, setName] = useState(folder?.name ?? '');
  const save = async () => {
    if (!name.trim()) return;
    try {
      const id = folder ? (await api.folderRename(folder.id, name), folder.id) : (await api.folderCreate(name)).id;
      bumpLibrary(); onDone?.(id); onClose();
    } catch (e) { toast(String(e), 'err'); }
  };
  return (
    <Modal title={t(folder ? 'folder.rename' : 'folder.new')} onClose={onClose} actions={<><button className="btn" onClick={onClose}>{t('common.cancel')}</button><button className="btn primary" onClick={save} disabled={!name.trim()} data-testid="folder-save">{t('common.save')}</button></>}>
      <div className="field"><label>{t('folder.name')}</label><input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && save()} maxLength={100} data-testid="folder-name" /></div>
    </Modal>
  );
}

/** Menu a tendina con le cartelle, "Senza cartella" e "Nuova cartella…". */
export function FolderSelect({ value, onChange, placeholder, testid }: { value: number | null; onChange: (id: number | null) => void; placeholder?: string; testid?: string }) {
  const t = useT();
  const folders = useFolders();
  const [creating, setCreating] = useState(false);
  return (
    <>
      <select className="input" aria-label={t('folder.label')} data-testid={testid} value={placeholder ? '' : value ?? 'none'}
        onChange={(e) => { const v = e.target.value; if (v === 'new') setCreating(true); else onChange(v === 'none' ? null : Number(v)); }}>
        {placeholder && <option value="" disabled>{placeholder}</option>}
        <option value="none">{t('folder.none')}</option>
        {folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
        <option value="new">{t('folder.newOption')}</option>
      </select>
      {creating && <FolderDialog onClose={() => setCreating(false)} onDone={onChange} />}
    </>
  );
}
