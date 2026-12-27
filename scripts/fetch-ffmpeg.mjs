// Prepara ffmpeg (serve solo per esportare i video MP4) per le piattaforme di destinazione.
// Uso: node scripts/fetch-ffmpeg.mjs [darwin-arm64 darwin-x64 win32-x64 linux-x64]
//
// - macOS: compilato dal sorgente ufficiale, licenza LGPL (scripts/build-ffmpeg-mac.sh)
// - Windows e Linux: build BtbN, licenza GPL v3, versione fissata e verificata con SHA-256
// Nessuna build con parti "nonfree": non sarebbe ridistribuibile. Vedi src-tauri/licenses/FFMPEG.txt.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const BTBN = 'https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45';
const MAC = '8.1.4-lgpl-videotoolbox-1';
const TARGETS = {
  'darwin-arm64': { triple: 'aarch64-apple-darwin', arch: 'arm64', id: MAC },
  'darwin-x64': { triple: 'x86_64-apple-darwin', arch: 'x86_64', id: MAC },
  'win32-x64': { triple: 'x86_64-pc-windows-msvc', ext: '.exe', pkg: 'ffmpeg-n8.1.3-1018-g945159fc5b-win64-gpl-8.1', arc: '.zip', id: '69f58130894c67902d03a475cc3faec8ed621118f803b32a954d430035762264' },
  'linux-x64': { triple: 'x86_64-unknown-linux-gnu', pkg: 'ffmpeg-n8.1.3-1018-g945159fc5b-linux64-gpl-8.1', arc: '.tar.xz', id: '3bd3f0fbc19de29dc1ab395ca8539cd4f202d6a95be6a7ff7a8e2ddb966f92da' },
};
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dir = path.join(root, 'src-tauri', 'binaries');
const wanted = process.argv.slice(2).length ? process.argv.slice(2) : [`${process.platform}-${process.arch}`];

mkdirSync(dir, { recursive: true });
for (const name of wanted) {
  const t = TARGETS[name];
  if (!t) throw new Error(`Piattaforma non gestita: ${name} (disponibili: ${Object.keys(TARGETS).join(', ')})`);
  const file = path.join(dir, `ffmpeg-${t.triple}${t.ext ?? ''}`);
  // il file .id accanto al binario evita di tenere per errore una build vecchia
  const idFile = path.join(dir, `${t.triple}.id`);
  if (existsSync(file) && existsSync(idFile) && readFileSync(idFile, 'utf8') === t.id) { console.log(`✓ ${name} già presente`); continue; }
  rmSync(idFile, { force: true });
  const tmp = mkdtempSync(path.join(os.tmpdir(), 'ffmpeg-'));
  try {
    const out = path.join(tmp, 'ffmpeg-out');
    if (t.arch) {
      if (process.platform !== 'darwin') throw new Error('ffmpeg per macOS si compila solo su un Mac.');
      console.log(`▶ ${name}: compilazione di ffmpeg (qualche minuto, solo la prima volta)…`);
      execFileSync('bash', [path.join(root, 'scripts/build-ffmpeg-mac.sh'), t.arch, out], { stdio: 'inherit' });
    } else {
      const url = `${BTBN}/${t.pkg}${t.arc}`;
      console.log(`↓ ${url}`);
      const res = await fetch(url);
      if (!res.ok) throw new Error(`Download fallito ${res.status} per ${name}`);
      const data = Buffer.from(await res.arrayBuffer());
      const sha = createHash('sha256').update(data).digest('hex');
      if (sha !== t.id) throw new Error(`Impronta SHA-256 inattesa per ${name}: ${sha}`);
      writeFileSync(path.join(tmp, `pkg${t.arc}`), data);
      const tar = process.platform === 'win32' ? path.join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar';
      execFileSync(tar, ['-xf', `pkg${t.arc}`], { cwd: tmp, stdio: 'inherit' });
      renameSync(path.join(tmp, t.pkg, 'bin', `ffmpeg${t.ext ?? ''}`), out);
    }
    copyFileSync(out, file);
    if (!t.ext) chmodSync(file, 0o755);
    writeFileSync(idFile, t.id);
    console.log(`✓ ${name} → ${file}`);
  } finally { rmSync(tmp, { recursive: true, force: true }); }
}
