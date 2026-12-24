// Scarica i binari ffmpeg statici (ffmpeg-static b6.1.1) per tutte le piattaforme di destinazione.
// Uso: node scripts/fetch-ffmpeg.mjs [darwin-arm64 darwin-x64 win32-x64]
import { createWriteStream, existsSync, mkdirSync, chmodSync, statSync } from 'node:fs';
import { createGunzip } from 'node:zlib';
import { pipeline } from 'node:stream/promises';
import { Readable } from 'node:stream';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RELEASE = 'b6.1.1';
const targets = process.argv.slice(2).length ? process.argv.slice(2) : ['darwin-arm64', 'darwin-x64', 'win32-x64'];
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

for (const t of targets) {
  const triple = { 'darwin-arm64': 'aarch64-apple-darwin', 'darwin-x64': 'x86_64-apple-darwin', 'win32-x64': 'x86_64-pc-windows-msvc' }[t];
  const dir = path.join(root, 'src-tauri', 'binaries');
  const file = path.join(dir, `ffmpeg-${triple}` + (t.startsWith('win32') ? '.exe' : ''));
  if (existsSync(file) && statSync(file).size > 1e6) { console.log(`✓ ${t} già presente`); continue; }
  mkdirSync(dir, { recursive: true });
  const url = `https://github.com/eugeneware/ffmpeg-static/releases/download/${RELEASE}/ffmpeg-${t}.gz`;
  console.log(`↓ ${url}`);
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Download fallito ${res.status} per ${t}`);
  await pipeline(Readable.fromWeb(res.body), createGunzip(), createWriteStream(file));
  if (!t.startsWith('win32')) chmodSync(file, 0o755);
  console.log(`✓ ${t} → ${file}`);
}
