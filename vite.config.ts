/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Tauri expects a fixed dev port and serves the built files from ../dist.
// `--mode mock` runs the UI in a normal browser with a pretend backend
// (used for UI development, screenshots and tests). The real app never uses it.
//
// Load-bearing settings, please keep them when editing this file:
// * `define.__MOCK__`: src/lib/api.ts reads it. Without it the app throws
//   "__MOCK__ is not defined" and the browser mock never loads data.
// * `test`: Vitest needs jsdom for the component tests.
// * `strictPort`: `tauri dev` waits for exactly http://localhost:5173.
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: '127.0.0.1',
    watch: {
      // Cargo writes and locks files under target/ while it builds (Windows reports
      // EBUSY when the watcher touches them), and src-tauri/ is Rust, which Tauri
      // watches itself.
      ignored: ['**/target/**', '**/src-tauri/**'],
      // Polling is only needed where file events do not arrive (network drives,
      // some synced folders, WSL on a Windows drive). Opt in with WATCH_POLLING=1.
      usePolling: process.env.WATCH_POLLING === '1',
      interval: 1000,
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  define: { __MOCK__: JSON.stringify(mode === 'mock' || mode === 'test') },
  build: {
    target: 'es2022',
    sourcemap: false,
    chunkSizeWarningLimit: 1500,
  },
  test: {
    environment: 'jsdom',
    globals: false,
    testTimeout: 60_000,
    include: ['src/**/*.test.{ts,tsx}'],
  },
}));
