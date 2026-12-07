/**
 * Module: Vite Build & Development Server Configuration
 * File Path: vite.config.ts
 * Architecture Role: Frontend Build Tooling & Bundler Pipeline
 * Dependencies & Triggers:
 *   - Consumed by Vite CLI (`npm run dev`, `npm run build`).
 *   - Integrates with Vue 3 SFC compiler plugin (`@vitejs/plugin-vue`).
 * Responsibilities:
 *   - Configure development server ports (5173 / 5174 HMR).
 *   - Direct HMR websocket connection when running inside Tauri dev host.
 *   - Exclude Rust `src-tauri` from frontend file watcher to prevent reload loops.
 * Exit Semantics & Design Rationale:
 *   - Strict port enforcement prevents silent port hopping that would decouple Tauri.
 *   - Human-Recoverable Operations Protocol:
 *     - Port Occupied: Fails fast rather than randomly picking another port.
 *   - Agent Quick Reference:
 *     - Dev port: 5173, HMR port: 5174
 */

import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import process from 'node:process';

const DEV_SERVER_PORT = 5173;
const HMR_WS_PORT = 5174;

const host = process.env.TAURI_DEV_HOST;

export default defineConfig(({ mode }) => ({
  plugins: [vue()],
  cacheDir: '.vite_cache',
  clearScreen: false,
  build: {
    sourcemap: false,
    minify: 'esbuild',
    reportCompressedSize: false,
  },
  esbuild:
    mode === 'production'
      ? {
          drop: ['debugger'],
          pure: ['console.debug'],
        }
      : undefined,
  server: {
    port: DEV_SERVER_PORT,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: HMR_WS_PORT,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
}));
