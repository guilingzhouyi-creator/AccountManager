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

createApp(App).mount('#app');

