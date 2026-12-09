/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Tauri expects a fixed dev port and serves the built files from ../dist.
// `--mode mock` runs the UI in a normal browser with a pretend backend
// (used for UI development, screenshots and tests). The real app never uses it.
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: '127.0.0.1' },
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
