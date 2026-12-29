import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import type { Plugin } from 'vite';

// The bundled fonts ship woff2 and woff. The app's web view reads woff2, so
// drop the fallback and keep the bundle about half the size.
const woff2Only: Plugin = {
  name: 'woff2-only',
  enforce: 'pre',
  transform(code, id) {
    if (id.includes('@fontsource') && id.includes('.css')) {
      return code.replace(/,\s*url\([^)]+\.woff\)\s*format\('woff'\)/g, '');
    }
  },
};

export default defineConfig({
  plugins: [woff2Only, svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // `npm run dev:web` serves the core over HTTP for work in a plain browser.
    proxy: { '/api': 'http://127.0.0.1:1421' },
  },
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true },
  test: { include: ['src/**/*.test.ts'] },
});
