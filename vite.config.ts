import path from 'node:path';
import { fileURLToPath } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const here = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { '@': path.resolve(here, 'src') } },
  clearScreen: false,
  server: {
    port: 1440,
    strictPort: true,
    // Only the UI source is watched: agent worktrees (.claude/worktrees), build output and test data
    // hold whole copies of the repo and made the dev server hang while crawling them.
    watch: { ignored: ['**/src-tauri/**', '**/.claude/**', '**/target/**', '**/tmp/**', '**/formal/**', '**/crates/**'] },
  },
  // Scan for dependencies from the app entry only, never from other folders in the repo.
  optimizeDeps: { entries: ['index.html'] },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: { target: 'es2022', sourcemap: false, chunkSizeWarningLimit: 1500 },
});
