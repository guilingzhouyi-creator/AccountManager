/**
 * Module: Web Application Client Entrypoint
 * File Path: src/main.ts
 * Architecture Role: Presentation Layer Root Bootstrap & DOM Mounting
 * Dependencies & Triggers:
 *   - Invoked by Vite dev server or production index.html script tag.
 *   - Mounts the root `App.vue` component to `#app`.
 * Responsibilities:
 *   - Instantiate Vue application instance.
 *   - Import global Tailwind and design system CSS.
 * Exit Semantics & Design Rationale:
 *   - Fast client hydration with zero unnecessary pre-flight latency.
 *   - Human-Recoverable Operations Protocol:
 *     - DOM Missing: Throws error to console if `#app` mounting root is absent.
 *   - Agent Quick Reference:
 *     - Root mount point: `createApp(App).mount('#app')`
 */

import { createApp } from 'vue';
import App from './App.vue';
import './styles.css';
import { api } from './api';

const RECENT_FE_ERRORS = new Map<string, number>();
const FE_ERROR_DEDUP_MS = 5000;

function forwardFrontendError(source: string, err: unknown, detail?: string) {
  const errText =
    err instanceof Error
      ? `${err.name}: ${err.message}${err.stack ? ` | stack=${err.stack.split('\n').slice(0, 4).join(' <- ')}` : ''}`
      : String(err);
  const body = detail ? `${detail} | ${errText}` : errText;
  const dedupKey = `${source}:${body}`;
  const now = Date.now();
  const prevTs = RECENT_FE_ERRORS.get(dedupKey);
  if (prevTs !== undefined && now - prevTs < FE_ERROR_DEDUP_MS) {
    return;
  }
  if (RECENT_FE_ERRORS.size > 50) {
    RECENT_FE_ERRORS.clear();
  }
  RECENT_FE_ERRORS.set(dedupKey, now);
  void api.logFromFrontend('error', body.slice(0, 1500), source);
}

const app = createApp(App);

app.config.errorHandler = (err, _instance, info) => {
  console.error('[Vue ErrorHandler]', info, err);
  forwardFrontendError('vue_error', err, `hook=${info}`);
};

if (typeof window !== 'undefined') {
  window.addEventListener('error', (event) => {
    const loc = event.filename ? `${event.filename}:${event.lineno}:${event.colno}` : 'unknown';
    forwardFrontendError('window_error', event.error ?? event.message, `at=${loc}`);
  });

  window.addEventListener('unhandledrejection', (event) => {
    forwardFrontendError('unhandled_rejection', event.reason);
  });
}

app.mount('#app');
