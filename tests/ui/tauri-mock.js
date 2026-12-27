// Backend Tauri simulato per verificare l'interfaccia nel browser (solo sviluppo/test, mai incluso nell'app).
(() => {
  window.__DSS_BASE__ = location.origin + '/mock';
  const cbs = new Map(); let cbId = 1; const listeners = new Map(); let evId = 1;
  const emit = (event, payload) => (listeners.get(event) || []).forEach((h) => cbs.get(h)?.({ event, id: 0, payload }));
  const now = new Date().toISOString();
  const full = { fullW: 4096, fullH: 2048, cropW: 4096, cropH: 2048, left: 0, top: 0 };
  const edits = { yaw: 0, pitch: 0, roll: 0, exposure: 0, contrast: 0, saturation: 0 };
  const mkProject = (id, name, kind) => ({ id, name, kind, createdAt: now, updatedAt: now, captureDate: '2026-06-14T18:32:05', masterFile: 'master.jpg', masterFormat: 'jpg', displayFile: 'display.jpg', previewFile: 'preview.jpg', thumbFile: 'thumb.jpg', width: 4096, height: 2048, fileSize: 3456789, crop: full, gps: { lat: 46.0037, lon: 8.9511, alt: 412 }, cameraModel: 'FC8482', sourcePath: '/Volumes/DJI/DCIM/PANORAMA/100_0001', sources: [], edits: { ...edits }, view: { yaw: 0, pitch: 0, fov: 90 }, stitchReport: null, heading: 0 });
  const projects = [mkProject('p1', 'Lago al tramonto', 'imported'), mkProject('p2', 'Sphere 14/06/2026 18:32', 'stitched')];
  const folders = []; let folderId = 0;
  const shots = [];
  [[0, 8, 0], [-35, 8, 22.5], [-65, 8, 0], [-90, 2, 0]].forEach(([pitch, n, off]) => { for (let i = 0; i < n; i++) shots.push({ yaw: ((off + i * 360 / n + 180) % 360) - 180, pitch }); });
  const files = shots.map((s, i) => ({ path: `/Volumes/DJI/DCIM/PANORAMA/100_0001/DJI_${String(i + 1).padStart(4, '0')}.JPG`, name: `DJI_${String(i + 1).padStart(4, '0')}.JPG`, size: 5e6, mtimeMs: 0, format: 'jpeg', width: 4032, height: 3024, model: 'FC8482', gimbal: { yaw: s.yaw, pitch: s.pitch, roll: 0 }, kind: 'sphere-source', kindReason: 'DJI' }));
  const fp = (s) => { const o = []; const hw = 35, hh = 27; for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) o.push([s.yaw + a * hw / Math.max(0.3, Math.cos(s.pitch * Math.PI / 180)), Math.max(-90, Math.min(90, s.pitch + b * hh))]); return o; };
  const coverage = { covered: 0.93, gaps: [], smallHoles: 0, skyFillFrom: 27, nadirFill: false, complete: true, missingMetadata: [] };
  const group = { id: 'g1', folder: '/Volumes/DJI/DCIM/PANORAMA/100_0001', files, captureDate: '2026-06-14T18:32:05', model: 'FC8482', rows: [{ pitch: 0, count: 8 }, { pitch: -35, count: 8 }, { pitch: -65, count: 8 }, { pitch: -90, count: 2 }], coverage, footprints: files.map((f, i) => ({ file: f.path, outline: fp(shots[i]) })) };
  const pano = { path: '/Users/test/DJI_0100.JPG', name: 'DJI_0100.JPG', size: 4.2e6, mtimeMs: 0, format: 'jpeg', width: 4096, height: 2048, model: 'FC8482', kind: 'equirect', kindReason: '2:1' };
  let settings = { language: 'it', stitchWidth: 8192, blendSharpness: 3, jpegQuality: 92, viewerSensitivity: 1, invertDrag: false, autoRotateSpeed: 6, maxThreads: 0, onboardingDone: false, checkUpdatesOnStart: false };
  let job = 0;
  const runJob = (kind, result, ms = 900) => { const id = `job${++job}`; const stages = ['verifica', 'decodifica', 'allineamento', 'fusione', 'completato']; let k = 0;
    const t = setInterval(() => { k++; const p = Math.min(1, k / 8); emit('job', { id, kind, label: kind, progress: p, stage: stages[Math.min(stages.length - 1, Math.floor(p * 4))], state: 'running' });
      if (p >= 1) { clearInterval(t); emit('job', { id, kind, label: kind, progress: 1, stage: 'completato', state: 'done', result: typeof result === 'function' ? result() : result }); } }, ms / 8);
    return id; };
  const report = { ok: true, status: 'success', images: 26, width: 8192, height: 4096, alignment: { meanScore: 0.94, minScore: 0.81, scoredImages: 26, maxAdjustDeg: 1.9, meanAdjustDeg: 0.7 }, coverage, warnings: ['Il cielo sopra 27° è stato ricostruito.'], errors: [], durationMs: 41200, poses: files.slice(0, 4).map((f, i) => ({ file: f.path, yaw: shots[i].yaw, pitch: shots[i].pitch, roll: 0, score: 0.9, gain: [1, 1, 1] })) };
  const handlers = {
    app_info: () => ({ version: '0.1.0', releasesUrl: 'https://github.com/sim40702-debug/360/releases', platform: 'macos', arch: 'aarch64', libraryPath: '/Users/test/Library/Application Support/app.spherestudio.desktop/library', cachePath: '/tmp', projects: projects.length, threads: 10, ffmpeg: { available: true, h265: true, version: '6.1.1' } }),
    get_settings: () => settings, set_settings: ({ settings: s }) => (settings = s),
    take_pending_open: () => [], clear_cache: () => 123456,
    scan_start: () => runJob('scan', { panoramas: [pano], groups: [group], others: [], errors: [{ path: '/x/non_immagine.jpg', message: 'File non riconosciuto come immagine' }], scanned: 28 }),
    thumbnail: () => 'thumb.jpg',
    import_start: () => runJob('import', { projects: [projects[0]], errors: [] }),
    stitch_check: () => ({ coverage, footprints: group.footprints }),
    stitch_start: ({ preview }) => runJob('stitch', preview ? { report, project: null, preview: 'prev.jpg' } : { report, project: { ...projects[1], stitchReport: report }, preview: null }, 1600),
    folder_list: () => folders.map((f) => ({ ...f, count: projects.filter((p) => p.folderId === f.id).length })),
    folder_create: ({ name }) => { if (folders.some((f) => f.name.toLowerCase() === name.trim().toLowerCase())) throw `Esiste già una cartella “${name.trim()}”`; const f = { id: ++folderId, name: name.trim(), count: 0 }; folders.push(f); return f; },
    folder_rename: ({ id, name }) => { folders.find((f) => f.id === id).name = name; },
    folder_delete: ({ id }) => { folders.splice(folders.findIndex((f) => f.id === id), 1); projects.forEach((p) => { if (p.folderId === id) p.folderId = null; }); },
    library_move: ({ ids, folder }) => { projects.forEach((p) => { if (ids.includes(p.id)) p.folderId = folder; }); },
    library_list: ({ query }) => projects.filter((p) => query.folder == null || (p.folderId ?? 0) === query.folder).filter((p) => !query.search || p.name.toLowerCase().includes(query.search.toLowerCase())),
    library_get: ({ id }) => projects.find((p) => p.id === id),
    library_rename: ({ id, name }) => Object.assign(projects.find((p) => p.id === id), { name }),
    library_delete: ({ id }) => { projects.splice(projects.findIndex((p) => p.id === id), 1); },
    library_update_view: ({ id, edits, view }) => Object.assign(projects.find((p) => p.id === id), { edits, view, updatedAt: new Date().toISOString() }),
    library_master_path: () => '/tmp/master.jpg',
    export_start: ({ options }) => runJob('export', { outputs: [options.destination], warnings: [] }),
    job_cancel: () => true,
    'plugin:notification|is_permission_granted': () => true, uninstall_plan: () => ({ supported: true, method: 'mac-trash', appPath: '/Applications/Sphere Studio.app', libraryPath: '/Users/test/Library/Application Support/app.spherestudio.desktop/library', dataPaths: ['a', 'b', 'c'] }),
    uninstall_run: () => { throw 'simulato: nessuna disinstallazione nel banco di prova'; },
    'plugin:event|listen': ({ event, handler }) => { if (!listeners.has(event)) listeners.set(event, []); listeners.get(event).push(handler); return evId++; },
    'plugin:event|unlisten': () => null,
    'plugin:dialog|open': () => '/Volumes/DJI/DCIM/PANORAMA/100_0001',
    'plugin:dialog|save': ({ options }) => '/Users/test/Desktop/' + (options?.defaultPath ?? 'out'),
    'plugin:opener|reveal_item_in_dir': () => null,
    'plugin:window|is_fullscreen': () => false, 'plugin:window|set_fullscreen': () => null,
    'plugin:updater|check': () => (location.hash === '#update' ? { rid: 1, currentVersion: '0.1.0', version: '0.2.0', date: null, body: 'Novità della versione 0.2.0', rawJson: {} } : null),
    'plugin:opener|open_url': () => null,
  };
  window.__MOCK_CALLS__ = [];
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback: (cb) => { const id = cbId++; cbs.set(id, cb); return id; },
    unregisterCallback: (id) => cbs.delete(id),
    convertFileSrc: (p) => p,
    invoke: async (cmd, args = {}) => {
      window.__MOCK_CALLS__.push(cmd);
      const h = handlers[cmd];
      if (!h) { console.error('mock: comando non gestito', cmd, args); throw `mock: ${cmd}`; }
      return h(args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})();
