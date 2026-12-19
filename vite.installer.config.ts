import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// The setup window's page (installer/ui), built to dist-installer for the installer crate.
// Paths are relative to the repository root, where npm runs this.
export default defineConfig({
  root: 'installer/ui',
  base: './',
  plugins: [react()],
  clearScreen: false,
  server: { port: 1430, strictPort: true },
  build: {
    target: 'es2022',
    sourcemap: false,
    outDir: '../../dist-installer',
    emptyOutDir: true,
  },
});
