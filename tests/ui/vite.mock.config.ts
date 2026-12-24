// Banco di prova dell'interfaccia: serve il renderer con un backend simulato (npm run ui:mock).
import { defineConfig, mergeConfig } from 'vite';
import fs from 'node:fs';
import path from 'node:path';
import base from '../../vite.config';

const root = path.resolve(__dirname, '../..');
const sample = path.join(root, 'testdata/DJI_0100_panorama_assemblato.JPG');

export default mergeConfig(base, defineConfig({
  server: { port: 1421, strictPort: true },
  plugins: [{
    name: 'tauri-mock',
    transformIndexHtml: (html) => html.replace('<head>', `<head><script>${fs.readFileSync(path.join(__dirname, 'tauri-mock.js'), 'utf8')}</script>`),
    configureServer(server) {
      server.middlewares.use('/mock', (_req, res) => {
        if (!fs.existsSync(sample)) { res.statusCode = 404; res.end('Esegui prima: npm run testdata'); return; }
        res.setHeader('Content-Type', 'image/jpeg');
        fs.createReadStream(sample).pipe(res);
      });
    },
  }],
}));
