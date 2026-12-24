// Prepara una nuova versione: aggiorna i numeri di versione, verifica il CHANGELOG, crea commit e tag.
// Uso: npm run release -- 0.1.0        (poi: git push && git push origin v0.1.0)
import { execSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const version = (process.argv[2] ?? '').replace(/^v/, '');
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error('Uso: npm run release -- <versione>   (es. 0.1.0)');
  process.exit(1);
}
const sh = (c) => execSync(c, { stdio: ['ignore', 'pipe', 'inherit'] }).toString().trim();

if (sh('git status --porcelain')) { console.error('✗ Ci sono modifiche non salvate: esegui prima il commit.'); process.exit(1); }
if (sh(`git tag -l v${version}`)) { console.error(`✗ Il tag v${version} esiste già.`); process.exit(1); }
if (!readFileSync('CHANGELOG.md', 'utf8').includes(`## [${version}]`)) {
  console.error(`✗ Aggiungi la sezione "## [${version}]" in CHANGELOG.md prima di rilasciare.`);
  process.exit(1);
}

const json = (f, fn) => { const o = JSON.parse(readFileSync(f, 'utf8')); fn(o); writeFileSync(f, JSON.stringify(o, null, 2) + '\n'); };
json('package.json', (o) => { o.version = version; });
json('src-tauri/tauri.conf.json', (o) => { o.version = version; });
writeFileSync('src-tauri/Cargo.toml', readFileSync('src-tauri/Cargo.toml', 'utf8').replace(/^version = ".*"$/m, `version = "${version}"`));
sh('npm install --package-lock-only --ignore-scripts');
sh('cargo update --manifest-path src-tauri/Cargo.toml -p dji-sphere-studio');

sh('git add package.json package-lock.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock');
sh(`git commit -m "Release v${version}"`);
sh(`git tag -a v${version} -m "DJI Sphere Studio v${version}"`);
console.log(`✓ Versione ${version} pronta (commit + tag v${version}).`);
console.log(`  Per pubblicarla:  git push && git push origin v${version}`);
console.log('  GitHub Actions creerà una release in bozza con gli installer: controllala e pubblicala.');
