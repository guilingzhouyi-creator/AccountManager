import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

// @ts-expect-error process is defined in node
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [vue()],
  cacheDir: '.vite_cache',
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 5174,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
});
