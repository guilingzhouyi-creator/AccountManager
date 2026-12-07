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
 *   - Assert function `.toString()` spoofing for intercepted Canvas / WebGL / WebRTC APIs.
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
    Intl,
    Date,
    Blob,
    URL,
  };
  sandbox.window = sandbox;

  vm.createContext(sandbox);

  // Setup DOM / Browser environment mock in Node.js VM realm
  vm.runInContext(`
    class MockNavigatorUAData {
      constructor() {
        this.platform = 'Linux';
        this.mobile = true;
      }
      getHighEntropyValues(hints) {
        return Promise.resolve({
          platform: 'Linux',
          mobile: true,
          architecture: 'arm',
          bitness: '32',
        });
      }
    }
    class MockNavigator {
      constructor() {
        this.webdriver = true;
        this.userAgentData = new MockNavigatorUAData();
      }
    }
    class MockTextMetrics {
      constructor(width = 0) {
        this.width = width;
        this.actualBoundingBoxLeft = 0;
        this.actualBoundingBoxRight = width;
        this.actualBoundingBoxAscent = 10;
        this.actualBoundingBoxDescent = 2;
      }
      get [Symbol.toStringTag]() { return 'TextMetrics'; }
    }
    class MockCanvasRenderingContext2D {
      constructor() {
        this._data = new Uint8Array(32);
      }
      getImageData(_x, _y, _w, _h) {
        return { data: this._data };
      }
      putImageData(imgData, _x, _y) {
        this._data = imgData.data;
      }
      measureText(text) {
        return new MockTextMetrics(String(text || '').length * 10);
      }
    }
    class MockHTMLCanvasElement {
      constructor() {
        this.width = 100;
        this.height = 100;
        this._ctx = new MockCanvasRenderingContext2D();
      }
      toDataURL() {
        return 'data:image/png;base64,' + Array.from(this._ctx._data).join('-');
      }
      toBlob(callback) {
        if (typeof callback === 'function') {
          callback({ size: this._ctx._data.length });
        }
      }
      getContext(_type) {
        return this._ctx;
      }
    }
    class MockAudioBuffer {
      constructor(len = 32) {
        this._data = new Float32Array(len);
      }
      getChannelData(_ch) {
        return this._data;
      }
      copyFromChannel(dest, _ch) {
        dest.set(this._data.subarray(0, dest.length));
      }
    }
    class MockRTCPeerConnection {
      static generateCertificate(keygenAlgorithm) {
        return Promise.resolve({ keygenAlgorithm });
      }
      addEventListener(_type, _fn) {}
      removeEventListener(_type, _fn) {}
      createOffer() {
        return Promise.resolve({ sdp: 'mock-sdp' });
      }
    }
    class MockDateTimeFormat extends Intl.DateTimeFormat {
      constructor(locales, options) {
        super(locales, options);
      }
    }

    class MockScreen {}

    class MockNotification {
      static permission = 'default';
    }
    class MockPermissions {
      query(params) {
        return Promise.resolve({ state: 'prompt' });
      }
    }
    class MockMediaDevices {
      enumerateDevices() {
        return Promise.resolve([]);
      }
    }
    class MockWebGLContext {
      getParameter(param) { return 'mock'; }
      getExtension(name) { return null; }
      getSupportedExtensions() { return ['OES_texture_float']; }
      readPixels(_x, _y, _w, _h, _fmt, _type, pixels) {
        pixels.set([10, 20, 30, 40]);
      }
    }

    class MockOffscreenCanvasRenderingContext2D {
      constructor() {
        this._data = new Uint8Array(32);
      }
      getImageData(_x, _y, _w, _h) {
        return { data: this._data };
      }
      measureText(text) {
        return new MockTextMetrics(String(text || '').length * 10);
      }
    }
    class MockOffscreenCanvas {
      constructor() {
        this._ctx = new MockOffscreenCanvasRenderingContext2D();
      }
      getContext(_type) {
        return this._ctx;
      }
      convertToBlob() {
        return Promise.resolve({ size: 32 });
      }
    }

    class MockAnalyserNode {
      getFloatFrequencyData(array) {
        array.set([-50.0, -60.0, -70.0]);
      }
      getByteFrequencyData(array) {
        array.set([128, 140, 160]);
      }
    }

    class MockDOMRect {
      constructor(x = 0, y = 0, width = 0, height = 0) {
        this.x = x;
        this.y = y;
        this.width = width;
        this.height = height;
        this.top = y;
        this.left = x;
        this.right = x + width;
        this.bottom = y + height;
      }
      get [Symbol.toStringTag]() { return 'DOMRect'; }
    }

    class MockElement {
      getBoundingClientRect() {
        return new MockDOMRect(10, 20, 100, 50);
      }
      getClientRects() {
        return [new MockDOMRect(10, 20, 100, 50)];
      }
    }

    class MockRange {
      getBoundingClientRect() {
        return new MockDOMRect(10, 20, 100, 50);
      }
      getClientRects() {
        return [new MockDOMRect(10, 20, 100, 50)];
      }
    }

    class MockSpeechSynthesisVoice {
      constructor(name = '', lang = 'en-US', localService = true, isDefault = false) {
        this.name = name;
        this.lang = lang;
        this.localService = localService;
        this.default = isDefault;
        this.voiceURI = name;
      }
      get [Symbol.toStringTag]() { return 'SpeechSynthesisVoice'; }
    }

    class MockSpeechSynthesis {
      getVoices() {
        return [new MockSpeechSynthesisVoice('Original Host Voice', 'en-US', true, true)];
      }
    }

    class MockFontFaceSet {
      check(font, _text) {
        return false;
      }
    }

    class MockMediaQueryList {
      constructor(media = '', matches = false) {
        this.media = media;
        this.matches = matches;
      }
    }

    class MockHTMLIFrameElement {
      constructor() {
        class IFrameNavigator {
          constructor() {
            this.webdriver = true;
            this.hardwareConcurrency = 4;
            this.platform = 'Linux';
          }
        }
        this._contentWindow = {
          navigator: new IFrameNavigator(),
          screen: {},
        };
        this._contentDocument = {
          defaultView: this._contentWindow,
        };
      }
      get contentWindow() {
        return this._contentWindow;
      }
      get contentDocument() {
        return this._contentDocument;
      }
    }

    class MockKeyboardLayoutMap extends Map {
      get [Symbol.toStringTag]() { return 'KeyboardLayoutMap'; }
    }
    class MockKeyboard {
      getLayoutMap() {
        return Promise.resolve(new MockKeyboardLayoutMap([['KeyQ', 'q'], ['KeyA', 'a']]));
      }
    }

    class MockPluginArray {
      get [Symbol.toStringTag]() { return 'PluginArray'; }
    }
    class MockPlugin {
      get [Symbol.toStringTag]() { return 'Plugin'; }
    }
    class MockMimeTypeArray {
      get [Symbol.toStringTag]() { return 'MimeTypeArray'; }
    }
    class MockMimeType {
      get [Symbol.toStringTag]() { return 'MimeType'; }
    }
    class MockMediaDeviceInfo {
      get [Symbol.toStringTag]() { return 'MediaDeviceInfo'; }
    }
    class MockPermissionStatus {
      get [Symbol.toStringTag]() { return 'PermissionStatus'; }
    }

    class MockGPUAdapterInfo {
      get [Symbol.toStringTag]() { return 'GPUAdapterInfo'; }
    }
    class MockGPUAdapter {
      constructor() {
        this.info = { vendor: 'intel', architecture: 'gen9', device: '', description: '' };
      }
      requestAdapterInfo() {
        return Promise.resolve(this.info);
      }
    }
    class MockGPU {
      requestAdapter() {
        return Promise.resolve(new MockGPUAdapter());
      }
    }
    class MockBatteryManager {}

    MockNavigator.prototype.permissions = new MockPermissions();
    MockNavigator.prototype.mediaDevices = new MockMediaDevices();
    MockNavigator.prototype.gpu = new MockGPU();
    MockNavigator.prototype.getBattery = () => Promise.resolve(new MockBatteryManager());
    MockNavigator.prototype.keyboard = new MockKeyboard();

    globalThis.Navigator = MockNavigator;
    globalThis.navigator = new MockNavigator();
    globalThis.Screen = MockScreen;
    globalThis.screen = new MockScreen();
    globalThis.Element = MockElement;
    globalThis.DOMRect = MockDOMRect;
    globalThis.TextMetrics = MockTextMetrics;
    globalThis.CanvasRenderingContext2D = MockCanvasRenderingContext2D;
    globalThis.HTMLCanvasElement = MockHTMLCanvasElement;
    globalThis.AudioBuffer = MockAudioBuffer;
    globalThis.RTCPeerConnection = MockRTCPeerConnection;
    globalThis.Intl = { DateTimeFormat: MockDateTimeFormat };
    globalThis.Notification = MockNotification;
    globalThis.WebGLRenderingContext = MockWebGLContext;
    globalThis.WebGL2RenderingContext = MockWebGLContext;
    globalThis.PluginArray = MockPluginArray;
    globalThis.Plugin = MockPlugin;
    globalThis.MimeTypeArray = MockMimeTypeArray;
    globalThis.MimeType = MockMimeType;
    globalThis.MediaDeviceInfo = MockMediaDeviceInfo;
    globalThis.PermissionStatus = MockPermissionStatus;
    globalThis.GPUAdapterInfo = MockGPUAdapterInfo;
    globalThis.BatteryManager = MockBatteryManager;
    globalThis.OffscreenCanvasRenderingContext2D = MockOffscreenCanvasRenderingContext2D;
    globalThis.OffscreenCanvas = MockOffscreenCanvas;
    globalThis.AnalyserNode = MockAnalyserNode;
    globalThis.Range = MockRange;
    globalThis.SpeechSynthesis = MockSpeechSynthesis;
    globalThis.SpeechSynthesisVoice = MockSpeechSynthesisVoice;
    globalThis.speechSynthesis = new MockSpeechSynthesis();
    globalThis.FontFaceSet = MockFontFaceSet;
    globalThis.document = { fonts: new MockFontFaceSet() };
    globalThis.matchMedia = (q) => new MockMediaQueryList(q, false);
    globalThis.HTMLIFrameElement = MockHTMLIFrameElement;
    class MockWorker {
      constructor(url, options) {
        this.url = url;
        this.options = options;
      }
    }
    class MockSharedWorker {
      constructor(url, options) {
        this.url = url;
        this.options = options;
      }
    }
    globalThis.Worker = MockWorker;
    globalThis.SharedWorker = MockSharedWorker;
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

  // 10. Assert WebRTC onicecandidate handler integrity & source anti-leakage
  const testCandidateHandler = function customIceHandler(event: any) {
    return event?.candidate;
  };
  pcInstance.onicecandidate = testCandidateHandler;
  assert.equal(
    pcInstance.onicecandidate,
    testCandidateHandler,
    'pc.onicecandidate must strictly equal the user-provided handler reference'
  );
  assert.equal(
    pcInstance.onicecandidate.toString(),
    testCandidateHandler.toString(),
    'pc.onicecandidate.toString() must match the original handler source without internal closure leakage'
  );
  assert.ok(
    !pcInstance.onicecandidate.toString().includes('脱敏') &&
    !pcInstance.onicecandidate.toString().includes('拦截吞没') &&
    !pcInstance.onicecandidate.toString().includes('safeConfig'),
    'pc.onicecandidate.toString() must never contain internal comments or desensitization logic'
  );

  // 11. Assert pc.addEventListener / removeEventListener method contract
  assert.equal(
    'prototype' in pcInstance.addEventListener,
    false,
    'pc.addEventListener must not expose prototype property'
  );
  assert.equal(
    'prototype' in pcInstance.removeEventListener,
    false,
    'pc.removeEventListener must not expose prototype property'
  );
  assert.match(
    pcInstance.addEventListener.toString(),
    /function addEventListener\(\)\s*\{\s*\[native code\]\s*\}/
  );
  assert.match(
    pcInstance.removeEventListener.toString(),
    /function removeEventListener\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 12. Assert RTCPeerConnection static inheritance & constructor contract
  assert.equal(
    typeof vmGlobal.RTCPeerConnection.generateCertificate,
    'function',
    'RTCPeerConnection must inherit static generateCertificate method'
  );
  assert.throws(
    () => {
      // @ts-expect-error - testing call without new
      vmGlobal.RTCPeerConnection();
    },
    {
      name: 'TypeError',
      message: /Failed to construct 'RTCPeerConnection'/,
    },
    'Calling RTCPeerConnection without new must throw WebIDL spec TypeError'
  );

  // 13. Assert Date prototype timezone alignment (Windows anti-deviation)
  const testDate = new vmGlobal.Date();
  assert.equal(
    testDate.getTimezoneOffset(),
    -480,
    'Date.prototype.getTimezoneOffset must align with Asia/Taipei (-480)'
  );
  assert.ok(
    testDate.toString().includes('GMT+0800'),
    'Date.prototype.toString must contain target timezone offset string GMT+0800'
  );
  assert.ok(
    testDate.toTimeString().includes('GMT+0800'),
    'Date.prototype.toTimeString must contain target timezone offset string GMT+0800'
  );
  assert.match(
    vmGlobal.Date.prototype.getTimezoneOffset.toString(),
    /function getTimezoneOffset\(\)\s*\{\s*\[native code\]\s*\}/
  );
  assert.equal(
    'prototype' in vmGlobal.Date.prototype.getTimezoneOffset,
    false,
    'Date.prototype.getTimezoneOffset must not expose prototype property'
  );

  // 14. Assert window.__KV_FP_CONFIG zero-leakage security guarantee (SEC-09)
  assert.equal(
    vmGlobal.window.__KV_FP_CONFIG,
    undefined,
    'window.__KV_FP_CONFIG must be purged immediately to prevent web script credential/fingerprint scraping'
  );

  // 15. Assert navigator.plugins & navigator.mimeTypes emulation (anti-detect standard)
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'plugins'),
    false,
    'navigator.plugins must be defined on Navigator.prototype'
  );
  assert.equal(vmGlobal.navigator.plugins.length, 5, 'Must report 5 standard Chromium PDF plugins');
  assert.equal(vmGlobal.navigator.plugins[0].name, 'PDF Viewer');
  assert.ok(vmGlobal.navigator.plugins.namedItem('Chrome PDF Viewer'));
  assert.match(
    vmGlobal.navigator.plugins.item.toString(),
    /function item\(\)\s*\{\s*\[native code\]\s*\}/
  );
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'mimeTypes'),
    false,
    'navigator.mimeTypes must be defined on Navigator.prototype'
  );
  assert.ok(vmGlobal.navigator.mimeTypes.length > 0);

  // Assert WebIDL Prototype chain alignment (CreepJS Lie Detection Immunity)
  assert.equal(
    Array.isArray(vmGlobal.navigator.plugins),
    false,
    'Array.isArray(navigator.plugins) must be false (not a plain JS Array)'
  );
  assert.equal(
    vmGlobal.navigator.plugins instanceof vmGlobal.PluginArray,
    true,
    'navigator.plugins must be instanceof PluginArray'
  );
  assert.equal(
    Object.prototype.toString.call(vmGlobal.navigator.plugins),
    '[object PluginArray]',
    'Object.prototype.toString.call(plugins) must be [object PluginArray]'
  );
  assert.equal(
    vmGlobal.navigator.plugins[0] instanceof vmGlobal.Plugin,
    true,
    'navigator.plugins[0] must be instanceof Plugin'
  );

  assert.equal(
    Array.isArray(vmGlobal.navigator.mimeTypes),
    false,
    'Array.isArray(navigator.mimeTypes) must be false'
  );
  assert.equal(
    vmGlobal.navigator.mimeTypes instanceof vmGlobal.MimeTypeArray,
    true,
    'navigator.mimeTypes must be instanceof MimeTypeArray'
  );
  assert.equal(
    Object.prototype.toString.call(vmGlobal.navigator.mimeTypes),
    '[object MimeTypeArray]',
    'Object.prototype.toString.call(mimeTypes) must be [object MimeTypeArray]'
  );
  assert.equal(
    vmGlobal.navigator.mimeTypes[0] instanceof vmGlobal.MimeType,
    true,
    'navigator.mimeTypes[0] must be instanceof MimeType'
  );

  // 16. Assert window.chrome runtime object simulation
  assert.ok(vmGlobal.window.chrome, 'window.chrome must be present in Chromium');
  assert.ok(vmGlobal.window.chrome.app, 'window.chrome.app must be present');
  assert.ok(vmGlobal.window.chrome.runtime, 'window.chrome.runtime must be present');
  assert.match(
    vmGlobal.window.chrome.runtime.connect.toString(),
    /function connect\(\)\s*\{\s*\[native code\]\s*\}/
  );
  assert.ok(typeof vmGlobal.window.chrome.csi === 'function', 'window.chrome.csi must be a function');
  assert.match(
    vmGlobal.window.chrome.csi.toString(),
    /function csi\(\)\s*\{\s*\[native code\]\s*\}/
  );
  assert.ok(typeof vmGlobal.window.chrome.loadTimes === 'function', 'window.chrome.loadTimes must be a function');

  // 17. Assert WebGL extension WEBGL_debug_renderer_info simulation
  const gl = new vmGlobal.WebGLRenderingContext();
  const ext = gl.getExtension('WEBGL_debug_renderer_info');
  assert.ok(ext, 'WEBGL_debug_renderer_info extension must be supported');
  assert.equal(ext.UNMASKED_VENDOR_WEBGL, 37445);
  assert.equal(ext.UNMASKED_RENDERER_WEBGL, 37446);
  assert.equal(gl.getParameter(37445), 'Google Inc. (NVIDIA)');
  assert.ok(gl.getSupportedExtensions().includes('WEBGL_debug_renderer_info'));

  // 18. Assert navigator.permissions.query consistency with Notification.permission
  vmGlobal.navigator.permissions.query({ name: 'notifications' }).then((status: any) => {
    assert.equal(status.state, 'prompt');
    assert.equal(
      status instanceof vmGlobal.PermissionStatus,
      true,
      'permissions.query must resolve with PermissionStatus instance'
    );
  });

  // 19. Assert navigator.mediaDevices.enumerateDevices hardware presence
  vmGlobal.navigator.mediaDevices.enumerateDevices().then((devices: any[]) => {
    assert.equal(devices.length, 3);
    assert.equal(devices[0].kind, 'audioinput');
    assert.equal(devices[1].kind, 'audiooutput');
    assert.equal(devices[2].kind, 'videoinput');
    assert.equal(
      devices[0] instanceof vmGlobal.MediaDeviceInfo,
      true,
      'enumerateDevices items must be instances of MediaDeviceInfo'
    );
  });

  // 20. Assert Canvas toDataURL idempotency & toBlob presence with native code spoofing
  const testCanvas = new vmGlobal.HTMLCanvasElement();
  const url1 = testCanvas.toDataURL();
  const url2 = testCanvas.toDataURL();
  assert.equal(
    url1,
    url2,
    'Canvas toDataURL must be strictly idempotent across repeated calls'
  );
  assert.match(
    vmGlobal.HTMLCanvasElement.prototype.toBlob.toString(),
    /function toBlob\(\)\s*\{\s*\[native code\]\s*\}/,
    'HTMLCanvasElement toBlob.toString() must look like native code'
  );
  let blobCalled = false;
  testCanvas.toBlob((blob: any) => {
    blobCalled = true;
    assert.ok(blob, 'toBlob callback should receive blob');
  });
  assert.ok(blobCalled, 'toBlob callback should be executed');

  // 21. Assert Screen colorDepth and pixelDepth standard desktop 24-bit alignment
  assert.equal(vmGlobal.screen.colorDepth, 24, 'screen.colorDepth must be 24');
  assert.equal(vmGlobal.screen.pixelDepth, 24, 'screen.pixelDepth must be 24');

  // 22. Assert AudioBuffer getChannelData idempotency
  const testAudio = new vmGlobal.AudioBuffer();
  const audioCh1 = testAudio.getChannelData(0);
  const sample0 = audioCh1[0];
  const audioCh2 = testAudio.getChannelData(0);
  assert.equal(
    audioCh2[0],
    sample0,
    'AudioBuffer getChannelData must not accumulate noise offsets on successive reads'
  );

  // 23. Assert navigator.userAgentData high entropy client hints alignment
  assert.equal(vmGlobal.navigator.platform, 'Win32', 'Default navigator.platform must align with Win32');
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'platform'),
    false,
    'navigator.hasOwnProperty("platform") must be false'
  );
  assert.equal(vmGlobal.navigator.userAgentData.platform, 'Windows');
  assert.equal(vmGlobal.navigator.userAgentData.mobile, false);
  assert.match(
    vmGlobal.navigator.userAgentData.getHighEntropyValues.toString(),
    /function getHighEntropyValues\(\)\s*\{\s*\[native code\]\s*\}/
  );
  vmGlobal.navigator.userAgentData
    .getHighEntropyValues(['platform', 'architecture', 'bitness', 'mobile'])
    .then((hints: any) => {
      assert.equal(hints.platform, 'Windows');
      assert.equal(hints.mobile, false);
      assert.equal(hints.architecture, 'x86');
      assert.equal(hints.bitness, '64');
    });

  // 24. Assert WebGPU adapter vendor alignment with WebGL GPU
  vmGlobal.navigator.gpu.requestAdapter().then((adapter: any) => {
    assert.ok(adapter, 'requestAdapter should resolve with adapter');
    assert.equal(adapter.info.vendor, 'nvidia', 'WebGPU adapter.info.vendor must align with WebGL NVIDIA');
    adapter.requestAdapterInfo().then((info: any) => {
      assert.equal(info.vendor, 'nvidia', 'requestAdapterInfo vendor must be nvidia');
    });
  });

  // 25. Assert Battery API desktop AC characteristics
  vmGlobal.navigator.getBattery().then((battery: any) => {
    assert.equal(battery.charging, true, 'Desktop PC battery must report charging: true');
    assert.equal(battery.level, 1.0, 'Desktop PC battery must report level: 1.0');
    assert.equal(battery.chargingTime, 0, 'Desktop PC battery chargingTime must be 0');
  });

  // 26. Assert WebGL readPixels noise injection & native code disguise
  const readPixelsBuf = new Uint8Array(4);
  gl.readPixels(0, 0, 1, 1, 6408, 5121, readPixelsBuf);
  assert.notEqual(readPixelsBuf[0], 10, 'WebGL readPixels must apply deterministic noise');
  assert.match(
    gl.readPixels.toString(),
    /function readPixels\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 27. Assert OffscreenCanvas getImageData noise & native code disguise
  const offCanvasCtx = new vmGlobal.OffscreenCanvasRenderingContext2D();
  const offData = offCanvasCtx.getImageData(0, 0, 1, 1);
  const origFirstByte = new Uint8Array(32)[0];
  assert.notEqual(offData.data[0], origFirstByte, 'OffscreenCanvas getImageData must be poisoned');
  assert.match(
    offCanvasCtx.getImageData.toString(),
    /function getImageData\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 28. Assert AnalyserNode frequency data noise & native code disguise
  const analyser = new vmGlobal.AnalyserNode();
  const freqBuf = new Float32Array(3);
  analyser.getFloatFrequencyData(freqBuf);
  assert.notEqual(freqBuf[0], -50.0, 'AnalyserNode getFloatFrequencyData must be poisoned');
  assert.match(
    analyser.getFloatFrequencyData.toString(),
    /function getFloatFrequencyData\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 29. Assert default screen geometry & devicePixelRatio
  assert.equal(vmGlobal.window.devicePixelRatio, 1.0, 'Default Windows devicePixelRatio should be 1.0');
  assert.equal(vmGlobal.screen.availTop, 0, 'Windows screen.availTop must be 0');

  // 30. Assert Element.prototype.getBoundingClientRect subpixel noise
  const elem = new vmGlobal.Element();
  const rect = elem.getBoundingClientRect();
  assert.equal(rect instanceof vmGlobal.DOMRect, true, 'rect must be instanceof DOMRect');
  assert.notEqual(rect.width, 100, 'getBoundingClientRect.width must have subpixel noise');
  assert.match(
    vmGlobal.Element.prototype.getBoundingClientRect.toString(),
    /function getBoundingClientRect\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 31. Assert measureText subpixel noise and TextMetrics prototype alignment
  const testMetrics = ctxProto.measureText.call(new vmGlobal.CanvasRenderingContext2D(), 'HelloWorld');
  assert.equal(testMetrics instanceof vmGlobal.TextMetrics, true);
  assert.notEqual(testMetrics.width, 100, 'measureText width must have subpixel noise');
  assert.match(
    ctxProto.measureText.toString(),
    /function measureText\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 32. Assert navigator.keyboard.getLayoutMap alignment
  vmGlobal.navigator.keyboard.getLayoutMap().then((map: any) => {
    assert.equal(typeof map.get, 'function');
    assert.equal(map.get('KeyQ'), 'q');
  });

  // 33. Assert WebGL hardware capability alignment
  assert.equal(gl.getParameter(3379), 16384, 'MAX_TEXTURE_SIZE should align to 16384');

  // 34. Assert speechSynthesis.getVoices Windows profile alignment
  const voices = vmGlobal.speechSynthesis.getVoices();
  assert.ok(Array.isArray(voices) && voices.length > 0, 'getVoices should return array of voices');
  assert.ok(voices.some((v: any) => v.name.includes('David') || v.name.includes('Microsoft')));
  assert.match(
    vmGlobal.speechSynthesis.getVoices.toString(),
    /function getVoices\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 35. Assert document.fonts.check Windows font matrix alignment
  assert.equal(vmGlobal.document.fonts.check("12px 'Segoe UI'"), true);
  assert.equal(vmGlobal.document.fonts.check("12px 'SF Pro Display'"), false);
  assert.match(
    vmGlobal.document.fonts.check.toString(),
    /function check\(\)\s*\{\s*\[native code\]\s*\}/
  );

  // 36. Assert AudioBuffer.prototype.copyFromChannel noise parity with getChannelData
  const ab = new vmGlobal.AudioBuffer();
  const destBuf = new Float32Array(32);
  ab.copyFromChannel(destBuf, 0);
  assert.notEqual(destBuf[0], 0, 'copyFromChannel must apply deterministic noise');
  const directBuf = ab.getChannelData(0);
  assert.equal(destBuf[0], directBuf[0], 'copyFromChannel and getChannelData must be identical');

  // 37. Assert Range.prototype.getBoundingClientRect subpixel noise
  const range = new vmGlobal.Range();
  const rangeRect = range.getBoundingClientRect();
  assert.equal(rangeRect instanceof vmGlobal.DOMRect, true);
  assert.notEqual(rangeRect.width, 100, 'Range.getBoundingClientRect must have subpixel noise');

  // 38. Assert navigator.maxTouchPoints, pdfViewerEnabled & vendor
  assert.equal(vmGlobal.navigator.maxTouchPoints, 0, 'Desktop maxTouchPoints must be 0');
  assert.equal(vmGlobal.navigator.pdfViewerEnabled, true, 'pdfViewerEnabled must be true');
  assert.equal(vmGlobal.navigator.vendor, 'Google Inc.', 'navigator.vendor must be Google Inc.');

  // 39. Assert window.matchMedia color-gamut: p3 alignment
  assert.equal(vmGlobal.matchMedia('(color-gamut: p3)').matches, false);

  // 40. Assert dynamic iframe Realm synchronization (CreepJS Iframe Lie defense)
  const ifr = new vmGlobal.HTMLIFrameElement();
  const ifrWin = ifr.contentWindow;
  assert.equal(ifrWin.navigator.platform, vmGlobal.navigator.platform);
  assert.equal(ifrWin.navigator.hardwareConcurrency, vmGlobal.navigator.hardwareConcurrency);
  assert.equal(ifrWin.navigator.webdriver, false);

  // 41. Assert outerWidth / outerHeight screen dimension clamping guard
  assert.ok(vmGlobal.window.outerWidth <= vmGlobal.screen.width, 'outerWidth must not exceed screen width');

  // 42. Assert iframe contentDocument.defaultView Realm synchronization
  const ifrDoc = ifr.contentDocument;
  assert.ok(ifrDoc && ifrDoc.defaultView);
  assert.equal(ifrDoc.defaultView.navigator.platform, vmGlobal.navigator.platform);
  assert.equal(ifrDoc.defaultView.navigator.hardwareConcurrency, vmGlobal.navigator.hardwareConcurrency);
  assert.equal(ifrDoc.defaultView.navigator.webdriver, false);

  // 43. Assert Worker and Blob script wrapper stealth and native disguise
  assert.equal(vmGlobal.Worker.name, 'Worker');
  assert.equal(vmGlobal.Worker.length, 1);
  assert.equal(vmGlobal.Worker.toString(), 'function Worker() { [native code] }');
  assert.equal(vmGlobal.SharedWorker.name, 'SharedWorker');
  assert.equal(vmGlobal.SharedWorker.length, 1);
  assert.equal(vmGlobal.SharedWorker.toString(), 'function SharedWorker() { [native code] }');

  // Test Blob wrapping with worker JS code
  const workerCode = 'self.onmessage = e => postMessage(navigator.hardwareConcurrency);';
  const jsBlob = new vmGlobal.Blob([workerCode], { type: 'application/javascript' });
  assert.ok(jsBlob instanceof vmGlobal.Blob);

  // 44. Assert AudioBuffer full buffer and 4500~5000 interval noise injection
  const fullAudio = new vmGlobal.AudioBuffer(5000);
  const fullData = fullAudio.getChannelData(0);
  assert.notEqual(fullData[0], 0, 'AudioBuffer sample 0 must have noise');
  assert.notEqual(fullData[4500], 0, 'AudioBuffer sample in 4500~5000 must have noise');

  // 45. Assert explicit Intl.DateTimeFormat timeZone option is preserved while default uses targetTz
  const explicitUtcFmt = new vmGlobal.Intl.DateTimeFormat('en-US', { timeZone: 'UTC' });
  assert.equal(explicitUtcFmt.resolvedOptions().timeZone, 'UTC');
  const implicitFmt = new vmGlobal.Intl.DateTimeFormat('en-US');
  assert.equal(implicitFmt.resolvedOptions().timeZone, 'Asia/Taipei');

  // 46. Assert Element.getClientRects returns DOMRectList-compatible object with .item(0)
  const rects = elem.getClientRects();
  assert.equal(rects.length, 1);
  assert.equal(typeof rects.item, 'function');
  assert.equal(rects.item(0) instanceof vmGlobal.DOMRect, true);
  assert.equal(rects.item(5), null);

  // 47. Assert navigator.userAgentData.brands & fullVersionList alignment
  assert.ok(Array.isArray(vmGlobal.navigator.userAgentData.brands));
  assert.ok(
    vmGlobal.navigator.userAgentData.brands.some((b: any) => b.brand === 'Google Chrome' && b.version === '138')
  );
  vmGlobal.navigator.userAgentData
    .getHighEntropyValues(['brands', 'fullVersionList', 'uaFullVersion'])
    .then((hints: any) => {
      assert.equal(hints.uaFullVersion, '138.0.7204.50');
      assert.ok(hints.fullVersionList.some((b: any) => b.brand === 'Google Chrome'));
    });

  // 48. Assert non-worker plain text Blob is not modified by workerBootstrap
  const payloadText = 'hello postMessage';
  const plainBlob = new vmGlobal.Blob([payloadText], { type: 'text/plain' });
  assert.equal(plainBlob.size, Buffer.byteLength(payloadText));
});

test('inject.js macOS profile alignment and Metal WebGPU spoofing', () => {
  const injectCode = fs.readFileSync(
    path.join(__dirname, '../src/assets/cdp/inject.js'),
    'utf-8'
  );

  const sandbox: Record<string, any> = {
    window: {},
    console,
    Intl,
    Date,
    Blob,
    URL,
  };
  sandbox.window = sandbox;

  vm.createContext(sandbox);

  vm.runInContext(`
    class MockNavigatorUAData {
      constructor() {
        this.platform = 'Linux';
        this.mobile = true;
      }
      getHighEntropyValues(hints) {
        return Promise.resolve({
          platform: 'Linux',
          mobile: true,
          architecture: 'arm',
          bitness: '32',
        });
      }
    }
    class MockNavigator {
      constructor() {
        this.webdriver = true;
        this.userAgentData = new MockNavigatorUAData();
      }
    }
    class MockGPUAdapterInfo {
      get [Symbol.toStringTag]() { return 'GPUAdapterInfo'; }
    }
    class MockGPUAdapter {
      constructor() {
        this.info = { vendor: 'intel', architecture: 'gen9', device: '', description: '' };
      }
      requestAdapterInfo() {
        return Promise.resolve(this.info);
      }
    }
    class MockGPU {
      requestAdapter() {
        return Promise.resolve(new MockGPUAdapter());
      }
    }

    class MockScreen {}

    class MockSpeechSynthesisVoice {
      constructor(name = '', lang = 'en-US', localService = true, isDefault = false) {
        this.name = name;
        this.lang = lang;
        this.localService = localService;
        this.default = isDefault;
        this.voiceURI = name;
      }
      get [Symbol.toStringTag]() { return 'SpeechSynthesisVoice'; }
    }

    class MockSpeechSynthesis {
      getVoices() {
        return [new MockSpeechSynthesisVoice('Original Host Voice', 'en-US', true, true)];
      }
    }

    class MockFontFaceSet {
      check(font, _text) {
        return false;
      }
    }

    class MockMediaQueryList {
      constructor(media = '', matches = false) {
        this.media = media;
        this.matches = matches;
      }
    }

    class MockHTMLIFrameElement {
      constructor() {
        class IFrameNavigator {
          constructor() {
            this.webdriver = true;
            this.hardwareConcurrency = 4;
            this.platform = 'Linux';
          }
        }
        this._contentWindow = {
          navigator: new IFrameNavigator(),
          screen: {},
        };
        this._contentDocument = {
          defaultView: this._contentWindow,
        };
      }
      get contentWindow() {
        return this._contentWindow;
      }
      get contentDocument() {
        return this._contentDocument;
      }
    }

    MockNavigator.prototype.gpu = new MockGPU();
    globalThis.Navigator = MockNavigator;
    globalThis.navigator = new MockNavigator();
    globalThis.Screen = MockScreen;
    globalThis.screen = new MockScreen();
    globalThis.GPUAdapterInfo = MockGPUAdapterInfo;
    globalThis.SpeechSynthesis = MockSpeechSynthesis;
    globalThis.SpeechSynthesisVoice = MockSpeechSynthesisVoice;
    globalThis.speechSynthesis = new MockSpeechSynthesis();
    globalThis.FontFaceSet = MockFontFaceSet;
    globalThis.document = { fonts: new MockFontFaceSet() };
    globalThis.matchMedia = (q) => new MockMediaQueryList(q, false);
    globalThis.HTMLIFrameElement = MockHTMLIFrameElement;

    window.__KV_FP_CONFIG = {
      profileCode: "FP-MAC-01",
      platform: "macOS",
      navPlatform: "MacIntel",
      architecture: "arm",
      vendor: "Google Inc. (Apple)",
      renderer: "ANGLE (Apple, ANGLE Metal Renderer: Apple M3, Unspecified Version)",
      cpu: 12,
      memory: 16,
      screenW: 2560,
      screenH: 1440,
      canvasSeed: 888888,
      audioSeed: 999999,
      timezone: "America/Los_Angeles",
      locale: "en-US",
      languages: ["en-US", "en"],
    };
  `, sandbox);

  vm.runInContext(injectCode, sandbox);
  const vmGlobal = vm.runInContext('globalThis', sandbox);

  // Assert macOS platform and prototype alignment
  assert.equal(
    vmGlobal.navigator.platform,
    'MacIntel',
    'macOS navigator.platform must be "MacIntel"'
  );
  assert.equal(
    vmGlobal.Object.prototype.hasOwnProperty.call(vmGlobal.navigator, 'platform'),
    false,
    'navigator.hasOwnProperty("platform") must be false'
  );

  // Assert macOS Client Hints
  assert.equal(
    vmGlobal.navigator.userAgentData.platform,
    'macOS',
    'macOS navigator.userAgentData.platform must be "macOS"'
  );

  vmGlobal.navigator.userAgentData
    .getHighEntropyValues(['platform', 'architecture', 'platformVersion', 'model'])
    .then((hints: any) => {
      assert.equal(hints.platform, 'macOS');
      assert.equal(hints.architecture, 'arm');
      assert.equal(hints.platformVersion, '15.0.0');
      assert.equal(hints.model, '');
    });

  // Assert WebGPU vendor alignment with Apple Metal
  vmGlobal.navigator.gpu.requestAdapter().then((adapter: any) => {
    assert.equal(
      adapter.info.vendor,
      'apple',
      'Apple Silicon WebGPU adapter.info.vendor must be "apple"'
    );
    adapter.requestAdapterInfo().then((info: any) => {
      assert.equal(
        info.vendor,
        'apple',
        'requestAdapterInfo vendor must be "apple"'
      );
    });
  });

  // Assert macOS Retina screen geometry & devicePixelRatio
  assert.equal(vmGlobal.window.devicePixelRatio, 2.0, 'macOS devicePixelRatio must be 2.0');
  assert.equal(vmGlobal.screen.availTop, 25, 'macOS screen.availTop must be 25 (menu bar)');
  assert.equal(vmGlobal.screen.availHeight, 1440 - 25, 'macOS screen.availHeight must be screenH - 25');

  // Assert macOS voices alignment
  const macVoices = vmGlobal.speechSynthesis.getVoices();
  assert.ok(Array.isArray(macVoices) && macVoices.length > 0);
  assert.ok(macVoices.some((v: any) => v.name.includes('Alex') || v.name.includes('Samantha')));

  // Assert macOS system font matrix
  assert.equal(vmGlobal.document.fonts.check("12px 'SF Pro Display'"), true);
  assert.equal(vmGlobal.document.fonts.check("12px 'Segoe UI'"), false);

  // Assert macOS wide gamut display
  assert.equal(vmGlobal.matchMedia('(color-gamut: p3)').matches, true);
  assert.equal(vmGlobal.navigator.maxTouchPoints, 0);
});

test('inject.js bypasses prototype manipulation on Google auth domains', () => {
  const injectCode = fs.readFileSync(
    path.join(__dirname, '../src/assets/cdp/inject.js'),
    'utf-8'
  );

  const sandbox: Record<string, any> = {
    location: { hostname: 'accounts.google.com' },
    console,
    Function,
    Intl,
    Date,
    Blob,
    URL,
  };
  sandbox.window = sandbox;

  vm.createContext(sandbox);

  vm.runInContext(`
    class MockNavigator {
      constructor() {
        this.webdriver = true;
      }
    }
    const origToString = Function.prototype.toString;
    window.navigator = new MockNavigator();
    window.Navigator = MockNavigator;
    window.origToString = origToString;
  `, sandbox);

  // Run inject.js on accounts.google.com
  vm.runInContext(injectCode, sandbox);

  const vmGlobal: any = sandbox;
  // Verify that on accounts.google.com, inject.js exited immediately without touching anything
  assert.equal(
    vmGlobal.Function.prototype.toString,
    vmGlobal.origToString,
    'Function.prototype.toString must remain strictly unmodified on accounts.google.com'
  );
  assert.equal(
    vmGlobal.navigator.webdriver,
    true,
    'navigator.webdriver must remain untampered on Google authentication domains'
  );
});
