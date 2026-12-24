import { defineConfig } from 'vite';

// Build del visualizzatore autonomo (pacchetti HTML offline) come singolo script IIFE,
// incorporato nel backend Rust (src-tauri/assets/viewer-standalone.js).
export default defineConfig({
  build: {
    outDir: 'src-tauri/assets',
    emptyOutDir: false,
    target: 'es2019',
    lib: { entry: 'src/viewer-standalone/main.ts', name: 'DSSViewerBundle', formats: ['iife'], fileName: () => 'viewer-standalone.js' },
    minify: true,
  },
});
