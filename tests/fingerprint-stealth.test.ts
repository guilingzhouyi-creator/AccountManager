/**
 * Module: Fingerprint & Stealth Anti-Bot Protection Test Suite
 * File Path: tests/fingerprint-stealth.test.ts
 * Architecture Role: Verification & Regression Test Suite
 * Dependencies & Triggers:
 *   - Executed via `npm test` using Node.js built-in test runner (`node:test`).
 *   - Tests `src/assets/cdp/inject.js`.
 * Responsibilities:
 *   - Assert `navigator.hasOwnProperty('webdriver') === false` to bypass anti-bot detections.
 *   - Assert `navigator.webdriver === false` and prototype inheritance.
 *   - Assert function `.toString()` `[native code]` spoofing for intercepted Canvas / WebGL / WebRTC APIs.
 *   - Assert unpatched user functions retain native source representation.
 * Exit Semantics & Design Rationale:
 *   - Non-zero on assertion failure to protect anti-detect isolation guarantees.
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

test('inject.js stealth hardening and prototype protection', () => {
  const injectCode = fs.readFileSync(
    path.join(__dirname, '../src/assets/cdp/inject.js'),
    'utf-8'
  );

  const sandbox: Record<string, any> = {
    window: {},
    console,
  };
  sandbox.window = sandbox;

  vm.createContext(sandbox);

  // Setup DOM / Browser environment mock in Node.js VM realm
  vm.runInContext(`
    class MockNavigator {
      constructor() {
        this.webdriver = true;
      }
    }
    class MockCanvasRenderingContext2D {
      getImageData(_x, _y, _w, _h) {
        return { data: new Uint8Array(32) };
      }
    }
    class MockHTMLCanvasElement {
      toDataURL() {
        return 'data:image/png;base64,mock';
      }
      getContext(_type) {
        return new MockCanvasRenderingContext2D();
      }
    }
    class MockRTCPeerConnection {
      addEventListener(_type, _fn) {}
      createOffer() {
        return Promise.resolve({ sdp: 'mock-sdp' });
      }
    }
    class MockDateTimeFormat {
      resolvedOptions() {
        return { timeZone: 'UTC', locale: 'en-US' };
      }
    }

    class MockScreen {}

    globalThis.Navigator = MockNavigator;
    globalThis.navigator = new MockNavigator();
    globalThis.Screen = MockScreen;
    globalThis.screen = new MockScreen();
    globalThis.CanvasRenderingContext2D = MockCanvasRenderingContext2D;
    globalThis.HTMLCanvasElement = MockHTMLCanvasElement;
    globalThis.RTCPeerConnection = MockRTCPeerConnection;
    globalThis.Intl = { DateTimeFormat: MockDateTimeFormat };
  `, sandbox);

  // Execute inject.js inside the isolated VM
  vm.runInContext(injectCode, sandbox);
  const vmGlobal = vm.runInContext('globalThis', sandbox);

  // 1. Assert navigator.webdriver prototype spoofing (SEC-04)
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'webdriver'),
    false,
    'navigator.hasOwnProperty("webdriver") must be false to evade anti-bot detection'
  );
  assert.equal(
    vmGlobal.navigator.webdriver,
    false,
    'navigator.webdriver must return false'
  );
  assert.equal(
    'webdriver' in vmGlobal.navigator,
    true,
    '"webdriver" in navigator must be true (standard browser spec)'
  );

  // 2. Assert hardware concurrency and device memory defined on prototype
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'hardwareConcurrency'),
    false,
    'navigator.hasOwnProperty("hardwareConcurrency") must be false'
  );
  assert.equal(vmGlobal.navigator.hardwareConcurrency, 12);

  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'language'),
    false,
    'navigator.hasOwnProperty("language") must be false'
  );

  // 3. Assert function .toString() [native code] disguise (SEC-05)
  const ctxProto = vmGlobal.CanvasRenderingContext2D.prototype;
  assert.match(
    ctxProto.getImageData.toString(),
    /function getImageData\(\)\s*\{\s*\[native code\]\s*\}/,
    'Canvas getImageData.toString() must look like native code'
  );

  assert.match(
    vmGlobal.HTMLCanvasElement.prototype.toDataURL.toString(),
    /function toDataURL\(\)\s*\{\s*\[native code\]\s*\}/,
    'HTMLCanvasElement toDataURL.toString() must look like native code'
  );

  assert.match(
    vmGlobal.Function.prototype.toString.call(ctxProto.getImageData),
    /\[native code\]/,
    'Function.prototype.toString.call(getImageData) must spoof native code'
  );

  assert.match(
    vmGlobal.Function.prototype.toString.toString(),
    /function toString\(\)\s*\{\s*\[native code\]\s*\}/,
    'Function.prototype.toString.toString() must disguise itself'
  );

  // 4. Assert Function.prototype.toString native identity and prototype absence
  assert.equal(
    vmGlobal.Function.prototype.toString.name,
    'toString',
    'Function.prototype.toString.name must be "toString" (not fakeToString)'
  );
  assert.equal(
    'prototype' in vmGlobal.Function.prototype.toString,
    false,
    'Function.prototype.toString must not possess a prototype property'
  );

  // 5. Assert unpatched functions retain standard source representation
  const sampleTestFunc = vm.runInContext('(() => function sampleTestFunc() { return 42; })()', sandbox);
  const unpatchedStr = vmGlobal.Function.prototype.toString.call(sampleTestFunc);
  assert.ok(
    unpatchedStr.includes('return 42'),
    'Unpatched functions must retain their actual source code string'
  );

  // 6. Assert getter toString disguise and prototype absence
  const navProto = vmGlobal.Object.getPrototypeOf(vmGlobal.navigator);
  const webdriverDesc = vmGlobal.Object.getOwnPropertyDescriptor(navProto, 'webdriver');
  assert.ok(webdriverDesc && typeof webdriverDesc.get === 'function');
  assert.match(
    webdriverDesc.get.toString(),
    /function get webdriver\(\)\s*\{\s*\[native code\]\s*\}/,
    'Getter toString() must match native getter pattern'
  );
  assert.equal(
    'prototype' in webdriverDesc.get,
    false,
    'Native getter must not possess a prototype property'
  );

  // 7. Assert patched methods do not expose prototype property
  assert.equal(
    'prototype' in ctxProto.getImageData,
    false,
    'Hooked Canvas method must not possess a prototype property'
  );

  // 8. Assert constructor identity preservation on wrapped classes
  const pcInstance = new vmGlobal.RTCPeerConnection();
  assert.equal(
    pcInstance.constructor,
    vmGlobal.RTCPeerConnection,
    'RTCPeerConnection instance constructor must equal window.RTCPeerConnection'
  );
  const dtfInstance = new vmGlobal.Intl.DateTimeFormat();
  assert.equal(
    dtfInstance.constructor,
    vmGlobal.Intl.DateTimeFormat,
    'DateTimeFormat instance constructor must equal Intl.DateTimeFormat'
  );

  // 9. Assert screen dimensions on Screen.prototype without instance leakage
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.screen, 'width'),
    false,
    'screen.hasOwnProperty("width") must be false (defined on Screen.prototype)'
  );
  assert.equal(vmGlobal.screen.width, 1920);
  assert.equal(vmGlobal.screen.height, 1080);
});
