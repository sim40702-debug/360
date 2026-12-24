import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Configurazione Vite per l'interfaccia Tauri.
export default defineConfig({
  plugins: [react()],
  root: 'src/renderer',
  base: './',
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { outDir: '../../dist', emptyOutDir: true, target: 'safari15', chunkSizeWarningLimit: 2000 },
  test: { root: '.', include: ['src/**/*.test.ts'] },
} as any);
