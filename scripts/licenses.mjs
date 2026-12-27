// Raccoglie le licenze delle librerie incluse nell'app in src-tauri/licenses/LIBRERIE.txt.
// Uso: npm run licenses   (da rilanciare quando cambiano le dipendenze)
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const OK = /MIT|Apache-2\.0|BSD|ISC|Zlib|Unicode|CC0|MPL-2\.0|0BSD|Unlicense|BSL-1\.0|CDLA-Permissive|IJG|NCSA|bzip2/;
const texts = new Map(); const rows = []; const odd = [];
const add = (name, version, license, dir, url) => {
  rows.push(`${name} ${version} | ${license ?? 'vedi testo'} | ${url ?? ''}`);
  if (!OK.test(license ?? '')) odd.push(`${name} ${version}: ${license}`);
  const files = existsSync(dir) ? readdirSync(dir).filter((f) => /^(licen[sc]e|copying|notice|unlicense)/i.test(f) && /^[^.]+(\.(txt|md))?$|LICENSE-/i.test(f)) : [];
  for (const f of files) {
    let t; try { t = readFileSync(path.join(dir, f), 'utf8').trim(); } catch { continue; }
    if (!texts.has(t)) texts.set(t, []);
    texts.get(t).push(`${name} ${version}`);
  }
};
const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--manifest-path', 'src-tauri/Cargo.toml'], { maxBuffer: 1 << 28 }));
const node = new Map(meta.resolve.nodes.map((n) => [n.id, n])); const seen = new Set();
const walk = (id) => { if (seen.has(id)) return; seen.add(id); for (const d of node.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) walk(d.pkg); };
walk(meta.resolve.root);
for (const p of meta.packages.filter((p) => seen.has(p.id) && p.id !== meta.resolve.root).sort((a, b) => a.name.localeCompare(b.name)))
  add(p.name, p.version, p.license, path.dirname(p.manifest_path), p.repository);
const npm = ['react', 'react-dom', 'scheduler', 'three', ...Object.keys(JSON.parse(readFileSync('package.json')).dependencies)];
for (const n of npm) {
  const dir = path.join('node_modules', n); const p = JSON.parse(readFileSync(path.join(dir, 'package.json')));
  add(n, p.version, p.license, dir, typeof p.repository === 'string' ? p.repository : p.repository?.url);
}
const line = '='.repeat(78);
writeFileSync('src-tauri/licenses/LIBRERIE.txt', `Librerie di terze parti incluse in Sphere Studio\n\n${rows.join('\n')}\n\n` +
  [...texts].map(([t, who]) => `${line}\n${[...new Set(who)].join(', ')}\n${line}\n\n${t}\n`).join('\n'));
console.log(`✓ ${rows.length} librerie, ${texts.size} testi di licenza`);
if (odd.length) { console.error(`✗ Licenze da controllare:\n  ${odd.join('\n  ')}`); process.exit(1); }
