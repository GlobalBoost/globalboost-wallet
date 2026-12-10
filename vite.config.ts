import { defineConfig, loadEnv } from 'vite';
import react from '@vitejs/plugin-react';

// VITE_BASE_PATH: "/" for a domain (ordpool.globalboost.ai), "/<repo>/" for a GitHub Pages project site.
// DEV_API_TARGET: where `npm run dev` proxies API, content and websocket requests.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), '');
  const target = env.DEV_API_TARGET || 'http://127.0.0.1:3000';
  return {
    base: env.VITE_BASE_PATH || '/',
    plugins: [react()],
    server: {
      port: 5173,
      proxy: {
        '/api/v1/ws': { target: target.replace(/^http/, 'ws'), ws: true },
        '/api': target,
        '/content': target,
        '/preview': target,
        '/r': target,
      },
      watch: {
        ignored: ['**/target/**', '**/.git/**', '**/node_modules/**'],
        usePolling: true,
        interval: 1000,
      },
    },
    build: {
      outDir: 'dist',
      sourcemap: false,
      chunkSizeWarningLimit: 800,
    },
  };
});