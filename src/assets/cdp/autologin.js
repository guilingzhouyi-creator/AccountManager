(() => {
  // 安全闭包沙箱：配置直接封闭于 IIFE 局部作用域，禁止挂载到 window，阻断反爬特征扫描与明文泄露 (SEC-09)
  const AUTH = globalThis.__KV_AUTH_INJECTED__ || (typeof window !== 'undefined' && window.__KV_AUTH) || {
    accountId: "",
    accountType: "Google",
    account: "",
    maskedAccount: "",
    password: "",
    recoveryEmail: "",
    secretKey: "",
    initialSecretKey: "",
    twofaModified: false,
    profileCode: "FP-000",
    proxyNode: "",
  };

  try {
    if (typeof window !== 'undefined' && window.__KV_AUTH) {
      delete window.__KV_AUTH;
    }
  } catch {}

  // --- Pure synchronous RFC 6238 TOTP (SHA-1 HMAC + Base32) ---
  function base32ToBytes(b32) {
    const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
    const cleaned = String(b32 || '').toUpperCase().replace(/[^A-Z2-7]/g, '');
    if (!cleaned) return new Uint8Array(0);
    let bits = 0, value = 0;
    const out = [];
    for (let i = 0; i < cleaned.length; i++) {
      const idx = alphabet.indexOf(cleaned[i]);
      if (idx === -1) continue;
      value = (value << 5) | idx;
      bits += 5;
      if (bits >= 8) {
        out.push((value >>> (bits - 8)) & 0xff);
        bits -= 8;
      }
    }
    return new Uint8Array(out);
  }

  function sha1Bytes(msgBytes) {
    function rotl(n, s) { return ((n << s) | (n >>> (32 - s))) >>> 0; }
    const ml = msgBytes.length;
    const bitLenHi = Math.floor((ml * 8) / 0x100000000);
    const bitLenLo = (ml * 8) >>> 0;
    const padLen = ((ml + 8) >> 6 << 6) + 64;
    const buf = new Uint8Array(padLen);
    buf.set(msgBytes);
    buf[ml] = 0x80;
    const dv = new DataView(buf.buffer);
    dv.setUint32(padLen - 8, bitLenHi, false);
    dv.setUint32(padLen - 4, bitLenLo, false);

    let h0 = 0x67452301, h1 = 0xefcdab89, h2 = 0x98badcfe, h3 = 0x10325476, h4 = 0xc3d2e1f0;
    const w = new Uint32Array(80);

    for (let off = 0; off < padLen; off += 64) {
      for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + i * 4, false);
      for (let i = 16; i < 80; i++) w[i] = rotl(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
      let a = h0, b = h1, c = h2, d = h3, e = h4;
      for (let i = 0; i < 80; i++) {
        let f, k;
        if (i < 20) { f = (b & c) | (~b & d); k = 0x5a827999; }
        else if (i < 40) { f = b ^ c ^ d; k = 0x6ed9eba1; }
        else if (i < 60) { f = (b & c) | (b & d) | (c & d); k = 0x8f1bbcdc; }
        else { f = b ^ c ^ d; k = 0xca62c1d6; }
        const temp = (rotl(a, 5) + f + e + k + w[i]) >>> 0;
        e = d; d = c; c = rotl(b, 30); b = a; a = temp;
      }
      h0 = (h0 + a) >>> 0;
      h1 = (h1 + b) >>> 0;
      h2 = (h2 + c) >>> 0;
      h3 = (h3 + d) >>> 0;
      h4 = (h4 + e) >>> 0;
    }
    const out = new Uint8Array(20);
    const outDv = new DataView(out.buffer);
    outDv.setUint32(0, h0, false);
    outDv.setUint32(4, h1, false);
    outDv.setUint32(8, h2, false);
    outDv.setUint32(12, h3, false);
    outDv.setUint32(16, h4, false);
    return out;
  }

  function hmacSha1(keyBytes, msgBytes) {
    let key = keyBytes;
    if (key.length > 64) key = sha1Bytes(key);
    const ipad = new Uint8Array(64);
    const opad = new Uint8Array(64);
    for (let i = 0; i < 64; i++) {
      const b = i < key.length ? key[i] : 0;
      ipad[i] = b ^ 0x36;
      opad[i] = b ^ 0x5c;
    }
    const innerInput = new Uint8Array(64 + msgBytes.length);
    innerInput.set(ipad, 0);
    innerInput.set(msgBytes, 64);
    const innerHash = sha1Bytes(innerInput);

    const outerInput = new Uint8Array(64 + 20);
    outerInput.set(opad, 0);
    outerInput.set(innerHash, 64);
    return sha1Bytes(outerInput);
  }

  function computeTotp(secret, nowMs) {
    const key = base32ToBytes(secret);
    if (!key.length) return '';
    const epochSec = Math.floor((nowMs || Date.now()) / 1000);
    const counter = Math.floor(epochSec / 30);
    const msg = new Uint8Array(8);
    const dv = new DataView(msg.buffer);
    dv.setUint32(0, Math.floor(counter / 0x100000000), false);
    dv.setUint32(4, counter >>> 0, false);
    const digest = hmacSha1(key, msg);
    const offset = digest[19] & 0x0f;
    const binCode =
      ((digest[offset] & 0x7f) << 24) |
      ((digest[offset + 1] & 0xff) << 16) |
      ((digest[offset + 2] & 0xff) << 8) |
      (digest[offset + 3] & 0xff);
    return String(binCode % 1000000).padStart(6, '0');
  }

  if (typeof document === 'undefined' || typeof window === 'undefined') return;
  try {
    if (window !== window.top) return;
  } catch {
    return;
  }
  if (!/^https?:$/i.test(location.protocol || '')) return;

  // 避免全局污染：闭包私有状态维护，禁止挂载到 window (SEC-09)
  let ensureMounted = null;

  function hashStr(str) {
    let h = 5381;
    for (let i = 0; i < str.length; i++) {
      h = ((h << 5) + h) + str.charCodeAt(i);
    }
    return (h >>> 0).toString(16);
  }

  // 内存镜像缓存
  const memoryCache = new Map();

  // 检查扩展私有会话存储是否可用
  const isChromeStorageSession =
    typeof chrome !== 'undefined' &&
    chrome.storage &&
    Boolean(chrome.storage.session);

  if (isChromeStorageSession) {
    try {
      chrome.storage.session.get(null, (items) => {
        if (items) {
          for (const k of Object.keys(items)) {
            memoryCache.set(k, String(items[k]));
          }
        }
      });
    } catch {}
  }

  function safeGetSession(k) {
    if (memoryCache.has(k)) return memoryCache.get(k);
    try {
      const hashedKey = '_h_' + hashStr(k);
      const val = sessionStorage.getItem(hashedKey);
      if (val !== null) {
        memoryCache.set(k, val);
        return val;
      }
    } catch {}
    return null;
  }

  function safeSetSession(k, v) {
    const val = String(v);
    memoryCache.set(k, val);
    if (isChromeStorageSession) {
      try {
        chrome.storage.session.set({ [k]: val });
      } catch {}
    }
    try {
      const hashedKey = '_h_' + hashStr(k);
      sessionStorage.setItem(hashedKey, val);
    } catch {}
  }

  function resetStepCooldowns() {
    for (const k of Array.from(memoryCache.keys())) {
      if (k.startsWith('step_')) {
        memoryCache.delete(k);
        if (isChromeStorageSession) {
          try { chrome.storage.session.remove(k); } catch {}
        }
        try {
          const hashedKey = '_h_' + hashStr(k);
          sessionStorage.removeItem(hashedKey);
        } catch {}
      }
    }
  }

  let autoEnabled = safeGetSession('autologin_enabled') === '1';
  let statusText = autoEnabled
    ? '⚡ 正在检测登录表单...'
    : '⏸ 智能填写助手就绪 (默认关闭自动填入，可点击下方按钮填入)';
  let statusUiUpdater = null;
  let lastFocusedInput = null;

  document.addEventListener('focusin', (e) => {
    if (e.target && e.target.tagName === 'INPUT') {
      lastFocusedInput = e.target;
    }
  }, true);

  function setStatus(msg) {
    statusText = msg;
    if (statusUiUpdater) statusUiUpdater();
  }

  function isVisible(el) {
    if (!el || !el.isConnected) return false;
    const style = window.getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden' || parseFloat(style.opacity) === 0) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 8 && rect.height > 8;
  }

  function findFirstVisible(selectors) {
    for (const sel of selectors) {
      const list = document.querySelectorAll(sel);
      for (const el of list) {
        if (isVisible(el) && !el.disabled && !el.readOnly) return el;
      }
    }
    return null;
  }

  function setNativeInputValue(input, val) {
    if (!input || val === undefined || val === null) return false;
    input.focus();
    try {
      input.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Process' }));
      input.dispatchEvent(new InputEvent('beforeinput', { bubbles: true, cancelable: true, data: val }));
    } catch {}
    const proto = (typeof HTMLTextAreaElement !== 'undefined' && input instanceof HTMLTextAreaElement)
      ? HTMLTextAreaElement.prototype
      : (window.HTMLInputElement ? window.HTMLInputElement.prototype : null);
    const setter = proto ? Object.getOwnPropertyDescriptor(proto, 'value')?.set : null;
    if (setter) {
      setter.call(input, val);
    } else {
      input.value = val;
    }
    try {
      input.dispatchEvent(new InputEvent('input', { bubbles: true, cancelable: true, data: val }));
    } catch {
      input.dispatchEvent(new Event('input', { bubbles: true, cancelable: true }));
    }
    try {
      input.dispatchEvent(new KeyboardEvent('keyup', { bubbles: true, cancelable: true, key: 'Process' }));
    } catch {}
    input.dispatchEvent(new Event('change', { bubbles: true, cancelable: true }));
    return true;
  }

  function clickButton(btn) {
    if (!btn) return false;
    btn.focus?.();
    let clientX = 0;
    let clientY = 0;
    try {
      const rect = btn.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        clientX = Math.round(rect.left + rect.width * (0.35 + Math.random() * 0.3));
        clientY = Math.round(rect.top + rect.height * (0.35 + Math.random() * 0.3));
      }
    } catch {}
    const mouseOpts = {
      bubbles: true,
      cancelable: true,
      clientX,
      clientY,
      screenX: clientX,
      screenY: clientY,
    };
    const hasPointer = typeof PointerEvent !== 'undefined';
    const pointerOpts = {
      ...mouseOpts,
      pointerId: 1,
      pointerType: 'mouse',
      isPrimary: true,
      width: 1,
      height: 1,
      pressure: 0.5,
    };
    if (hasPointer) {
      try { btn.dispatchEvent(new PointerEvent('pointerover', pointerOpts)); } catch {}
    }
    btn.dispatchEvent(new MouseEvent('mouseover', mouseOpts));
    if (hasPointer) {
      try { btn.dispatchEvent(new PointerEvent('pointerenter', pointerOpts)); } catch {}
    }
    btn.dispatchEvent(new MouseEvent('mouseenter', mouseOpts));
    if (hasPointer) {
      try { btn.dispatchEvent(new PointerEvent('pointermove', pointerOpts)); } catch {}
    }
    btn.dispatchEvent(new MouseEvent('mousemove', mouseOpts));
    if (hasPointer) {
      try { btn.dispatchEvent(new PointerEvent('pointerdown', pointerOpts)); } catch {}
    }
    btn.dispatchEvent(new MouseEvent('mousedown', mouseOpts));
    setTimeout(() => {
      try {
        if (hasPointer) {
          try { btn.dispatchEvent(new PointerEvent('pointerup', pointerOpts)); } catch {}
        }
        btn.dispatchEvent(new MouseEvent('mouseup', mouseOpts));
        btn.click();
      } catch {}
    }, 60 + Math.floor(Math.random() * 40));
    return true;
  }

  function canRunStep(key, cooldownMs = 3500) {
    const k = 'step_' + key;
    const now = Date.now();
    const last = parseInt(safeGetSession(k) || '0', 10);
    if (now - last < cooldownMs) return false;
    safeSetSession(k, String(now));
    return true;
  }

  function getActiveTotpSecret() {
    return AUTH.secretKey || AUTH.initialSecretKey || '';
  }

  function fillOtpCodeOnPage(code) {
    if (!code) return false;
    const digitInputs = Array.from(
      document.querySelectorAll(
        'input[type="tel"], input[data-testid*="otp"], input[autocomplete="one-time-code"], input[name^="code"], input[id^="code"], input[name^="otp"], input[id^="otp"]'
      )
    ).filter(isVisible);

    if (digitInputs.length === 6) {
      for (let i = 0; i < 6; i++) {
        setNativeInputValue(digitInputs[i], code[i]);
      }
      return true;
    }
    const singleTotp = findFirstVisible([
      'input#totpPin',
      'input[name="totpPin"]',
      'input[name="code"]',
      'input[type="tel"]',
      'input[type="text"][maxlength="6"]',
      'input[autocomplete="one-time-code"]',
    ]);
    if (singleTotp) {
      setNativeInputValue(singleTotp, code);
      return true;
    }
    return false;
  }

  function runGoogleFlow(force = false) {
    const totpInput = findFirstVisible([
      'input#totpPin',
      'input[name="totpPin"]',
      'input[type="tel"][name="code"]',
      'input[type="tel"]',
      'input[autocomplete="one-time-code"]',
    ]);
    const secret = getActiveTotpSecret();
    if (totpInput && secret) {
      if (force || canRunStep('google_totp', 4500)) {
        const code = computeTotp(secret, Date.now());
        setNativeInputValue(totpInput, code);
        setStatus('⚡ 已填入 2FA 验证码 (' + code + ')，请点击「下一步」或按回车');
      }
      return;
    }

    const recInput = findFirstVisible([
      'input#knowledge-preregistered-email-response',
      'input[name="knowledgePreregisteredEmailResponse"]',
      'input[type="email"]',
    ]);
    if (recInput && AUTH.recoveryEmail) {
      if (force || canRunStep('google_rec', 4500)) {
        setNativeInputValue(recInput, AUTH.recoveryEmail);
        setStatus('⚡ 已填入辅助邮箱，请点击「下一步」或按回车');
      }
      return;
    }

    const totpChallengeOption = document.querySelector(
      'div[data-challengetype="6"], li div[data-challengetype="6"]'
    );
    if (totpChallengeOption && isVisible(totpChallengeOption) && getActiveTotpSecret() && (force || canRunStep('google_pick_totp', 4200))) {
      setStatus('⚡ 已点击验证码选项，请按提示完成 2FA 验证');
      return;
    }
    const recChallengeOption = document.querySelector(
      'div[data-challengetype="12"], li div[data-challengetype="12"]'
    );
    if (recChallengeOption && isVisible(recChallengeOption) && AUTH.recoveryEmail && (force || canRunStep('google_pick_rec', 4200))) {
      setStatus('⚡ 请点击下方确认辅助邮箱选项进行安全验证');
      return;
    }

    const pwdInput = findFirstVisible([
      'input[type="password"][name="Passwd"]',
      'input[type="password"][name="password"]',
      'input[type="password"]',
      'input[name="Passwd"]',
      'input[autocomplete="current-password"]',
      'input[aria-label*="密码"]',
      'input[aria-label*="Password"]',
      '#password input[type="password"]',
    ]);
    if (pwdInput && AUTH.password) {
      if (force || canRunStep('google_pwd', 4500)) {
        setNativeInputValue(pwdInput, AUTH.password);
        setStatus('⚡ 已安全填入 Google 密码，请点击「下一步」或按回车');
      }
      return;
    }

    const emailInput = findFirstVisible([
      'input#identifierId',
      'input[name="identifier"]',
      'input[type="email"][name="identifier"]',
      'input[type="email"]',
      'input[autocomplete="username"]',
      'input[aria-label*="邮箱"]',
      'input[aria-label*="Email"]',
      'input[type="text"][name="identifier"]',
    ]);
    if (emailInput && AUTH.account) {
      if (force || canRunStep('google_email', 4500)) {
        setNativeInputValue(emailInput, AUTH.account);
        setStatus('⚡ 已安全填入 Google 账号，请点击「下一步」或按回车');
      }
      return;
    }
  }

  function runChatGPTFlow(force = false) {
    const chatLoginBtn = findFirstVisible([
      'button[data-testid="login-button"]',
      'button[data-testid="welcome-login-button"]',
    ]);
    if (chatLoginBtn && (force || canRunStep('chatgpt_click_login', 5000))) {
      setStatus('⚡ 正在进入 ChatGPT 登录页...');
      clickButton(chatLoginBtn);
      return;
    }

    const emailInput = findFirstVisible([
      'input#email-input',
      'input[name="email"]',
      'input[type="email"]',
      'input[name="username"]',
    ]);
    if (emailInput && AUTH.account && !emailInput.value) {
      if (force || canRunStep('chatgpt_email', 4500)) {
        setNativeInputValue(emailInput, AUTH.account);
        setStatus('⚡ 已填入 ChatGPT 账号，提交中...');
        setTimeout(() => {
          const nextBtn = findFirstVisible([
            'button[type="submit"]',
            'button.continue-btn',
            'button[data-action-button-primary="true"]',
          ]);
          if (nextBtn) clickButton(nextBtn);
        }, 450);
      }
      return;
    }

    const pwdInput = findFirstVisible([
      'input#password',
      'input[name="password"]',
      'input[type="password"]',
    ]);
    if (pwdInput && AUTH.password && !pwdInput.value) {
      if (force || canRunStep('chatgpt_pwd', 4500)) {
        setNativeInputValue(pwdInput, AUTH.password);
        setStatus('⚡ 已填入 ChatGPT 密码，提交中...');
        setTimeout(() => {
          const nextBtn = findFirstVisible([
            'button[type="submit"]',
            'button[data-action-button-primary="true"]',
          ]);
          if (nextBtn) clickButton(nextBtn);
        }, 450);
      }
      return;
    }

    const secret = getActiveTotpSecret();
    if (secret && (force || canRunStep('chatgpt_totp', 4500))) {
      const code = computeTotp(secret, Date.now());
      if (fillOtpCodeOnPage(code)) {
        setStatus('⚡ 已填入 ChatGPT 2FA 验证码: ' + code);
        setTimeout(() => {
          const nextBtn = findFirstVisible([
            'button[type="submit"]',
            'button[data-action-button-primary="true"]',
          ]);
          if (nextBtn) clickButton(nextBtn);
        }, 450);
      }
    }
  }

  function runGenericFlow(force) {
    const emailInput = findFirstVisible([
      'input[type="email"]',
      'input[name="email"]',
      'input[name="username"]',
      'input[name="identifier"]',
      'input[autocomplete="username"]',
    ]);
    if (emailInput && AUTH.account && !emailInput.value) {
      if (force || canRunStep('generic_email', 4500)) {
        setNativeInputValue(emailInput, AUTH.account);
        setStatus('⚡ 已填入登录账号');
        return;
      }
    }

    const pwdInput = findFirstVisible([
      'input[type="password"]',
      'input[name="password"]',
      'input[autocomplete="current-password"]',
    ]);
    if (pwdInput && AUTH.password && !pwdInput.value) {
      if (force || canRunStep('generic_pwd', 4500)) {
        setNativeInputValue(pwdInput, AUTH.password);
        setStatus('⚡ 已填入登录密码');
        return;
      }
    }

    const secret = getActiveTotpSecret();
    if (secret && (force || canRunStep('generic_totp', 4500))) {
      const code = computeTotp(secret, Date.now());
      if (fillOtpCodeOnPage(code)) {
        setStatus('⚡ 已填入 2FA 验证码: ' + code);
      }
    }
  }

  function runAutoLoginTick(force = false) {
    if (!autoEnabled && !force) return;
    if (force) resetStepCooldowns();
    const host = location.hostname.toLowerCase();
    if (host.includes('google.com')) {
      runGoogleFlow(force);
    } else if (host.includes('chatgpt.com') || host.includes('openai.com')) {
      runChatGPTFlow(force);
    } else if (AUTH.account || AUTH.password) {
      runGenericFlow(force);
    }
  }

  let minimized = false;
  let mountedHostEl = null;

  function mountCapsule() {
    const rootTarget = document.body || document.documentElement;
    if (!rootTarget) return;
    if (mountedHostEl && mountedHostEl.isConnected) {
      if (document.body && mountedHostEl.parentElement !== document.body) {
        try { document.body.appendChild(mountedHostEl); } catch {}
      }
      return;
    }
    const hostEl = document.createElement('div');
    // 不设置固定特征 ID，杜绝 document.getElementById('__kv_autologin_host') 自动化感知 (SEC-09)
    hostEl.style.cssText =
      'all: initial; position: fixed; top: 14px; right: 14px; z-index: 2147483647; ' +
      'font-family: system-ui, -apple-system, "Segoe UI", sans-serif; pointer-events: auto;';
    const shadow = hostEl.attachShadow({ mode: 'closed' });
    mountedHostEl = hostEl;

    const style = document.createElement('style');
    style.textContent = `
      .kv-box {
        background: rgba(15, 23, 42, 0.94);
        backdrop-filter: blur(10px);
        color: #f8fafc;
        border: 1px solid rgba(56, 189, 248, 0.35);
        border-radius: 12px;
        padding: 10px 12px;
        width: 270px;
        box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
        font-size: 12px;
        line-height: 1.4;
        user-select: none;
      }
      .kv-box.minimized {
        width: auto;
        padding: 6px 11px;
        border-radius: 999px;
        cursor: pointer;
        display: flex;
        align-items: center;
        gap: 6px;
      }
      .kv-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 6px;
        padding-bottom: 5px;
        border-bottom: 1px solid rgba(148, 163, 184, 0.18);
      }
      .kv-title {
        font-weight: 700;
        color: #38bdf8;
        font-size: 12px;
        display: flex;
        align-items: center;
        gap: 5px;
      }
      .kv-actions-top {
        display: flex;
        align-items: center;
        gap: 5px;
      }
      .kv-mini-btn {
        background: rgba(255,255,255,0.08);
        color: #cbd5e1;
        border: 1px solid rgba(255,255,255,0.14);
        border-radius: 5px;
        padding: 2px 6px;
        font-size: 11px;
        cursor: pointer;
      }
      .kv-mini-btn.active {
        background: rgba(16, 185, 129, 0.22);
        color: #34d399;
        border-color: rgba(16, 185, 129, 0.45);
      }
      .kv-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 5px;
        color: #cbd5e1;
        font-size: 11.5px;
      }
      .kv-totp {
        font-family: ui-monospace, Consolas, monospace;
        font-weight: 700;
        color: #34d399;
        background: rgba(16, 185, 129, 0.14);
        padding: 1px 6px;
        border-radius: 5px;
        cursor: pointer;
      }
      .kv-status {
        background: rgba(30, 41, 59, 0.9);
        color: #e2e8f0;
        padding: 5px 8px;
        border-radius: 6px;
        font-size: 11px;
        margin: 6px 0;
        border-left: 3px solid #38bdf8;
      }
      .kv-btns {
        display: flex;
        flex-wrap: wrap;
        gap: 5px;
        margin-top: 6px;
      }
      .kv-btn {
        flex: 1 1 auto;
        background: rgba(56, 189, 248, 0.15);
        color: #bae6fd;
        border: 1px solid rgba(56, 189, 248, 0.32);
        border-radius: 6px;
        padding: 4px 7px;
        font-size: 11px;
        font-weight: 600;
        cursor: pointer;
        text-align: center;
      }
      .kv-btn:hover {
        background: rgba(56, 189, 248, 0.28);
        color: #fff;
      }
      .kv-btn.primary {
        background: #0284c7;
        color: #fff;
        border-color: #38bdf8;
      }
    `;

    const container = document.createElement('div');
    container.className = 'kv-box';
    shadow.appendChild(style);
    shadow.appendChild(container);
    rootTarget.appendChild(hostEl);

    function copyToClipboard(text) {
      if (!text) return Promise.resolve(false);
      if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
        return navigator.clipboard.writeText(text).catch(() => fallbackCopy(text));
      }
      return Promise.resolve(fallbackCopy(text));
    }

    function fallbackCopy(text) {
      try {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.style.cssText = 'position:fixed;top:-9999px;left:-9999px;opacity:0;pointer-events:none;';
        (document.body || document.documentElement).appendChild(ta);
        ta.focus();
        ta.select();
        const ok = document.execCommand('copy');
        ta.remove();
        return ok;
      } catch {
        return false;
      }
    }

    function fillIntoFocusedOrTarget(val, label, fallbackSelectors) {
      if (!val) {
        setStatus('⚠️ 此账号无' + label + '数据');
        return;
      }
      let target = (lastFocusedInput && isVisible(lastFocusedInput)) ? lastFocusedInput : null;
      if (!target && fallbackSelectors) target = findFirstVisible(fallbackSelectors);
      if (target) {
        setNativeInputValue(target, val);
        setStatus('✅ 已填入' + label);
      } else {
        copyToClipboard(val);
        setStatus('📋 未找到输入框，已复制' + label + '到剪贴板');
      }
    }

    function mkEl(tag, className, text) {
      const el = document.createElement(tag);
      if (className) el.className = className;
      if (text !== undefined && text !== null) el.textContent = String(text);
      return el;
    }

    function render() {
      try {
        const secret = getActiveTotpSecret();
        const nowSec = Math.floor(Date.now() / 1000);
        const rem = 30 - (nowSec % 30);
        const code = secret ? computeTotp(secret, Date.now()) : '';
        const fmtCode = code ? code.slice(0, 3) + ' ' + code.slice(3) : '无 2FA';

        if (minimized) {
          container.className = 'kv-box minimized';
          const s1 = mkEl('span', '', '🔐 ' + AUTH.profileCode);
          s1.style.cssText = 'color:#38bdf8;font-weight:700;';
          const s2 = mkEl('span', '', fmtCode);
          s2.style.cssText = 'color:#34d399;font-family:monospace;';
          container.replaceChildren(s1, s2);
          container.onclick = () => {
            minimized = false;
            render();
          };
          return;
        }

        container.onclick = null;
        container.className = 'kv-box';

        const head = mkEl('div', 'kv-head');
        const title = mkEl('span', 'kv-title', '🔐 智能管家 · ' + AUTH.profileCode);
        const actionsTop = mkEl('div', 'kv-actions-top');
        const toggleBtn = mkEl(
          'button',
          'kv-mini-btn' + (autoEnabled ? ' active' : ''),
          autoEnabled ? '自动: 开' : '自动: 关'
        );
        toggleBtn.onclick = (e) => {
          e.stopPropagation();
          autoEnabled = !autoEnabled;
          safeSetSession('autologin_enabled', autoEnabled ? '1' : '0');
          setStatus(
            autoEnabled
              ? '⚡ 已开启自动登录检测'
              : '⏸ 默认关闭自动填入，可点击下方按钮一键填入'
          );
          render();
          if (autoEnabled) runAutoLoginTick(true);
        };
        const minBtn = mkEl('button', 'kv-mini-btn', '—');
        minBtn.title = '收起';
        minBtn.onclick = (e) => {
          e.stopPropagation();
          minimized = true;
          render();
        };
        actionsTop.append(toggleBtn, minBtn);
        head.append(title, actionsTop);

        const row = mkEl('div', 'kv-row');
        const accSpan = mkEl('span', '', AUTH.maskedAccount || AUTH.account);
        accSpan.title = AUTH.account;
        accSpan.style.cssText =
          'overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:145px;';
        const totpSpan = mkEl('span', 'kv-totp', fmtCode + ' (' + rem + 's)');
        totpSpan.title = '点击复制 2FA';
        totpSpan.onclick = (e) => {
          e.stopPropagation();
          if (code) {
            copyToClipboard(code);
            setStatus('📋 已复制 2FA 验证码: ' + code);
          }
        };
        row.append(accSpan, totpSpan);

        const statusEl = mkEl('div', 'kv-status', statusText);

        const btns = mkEl('div', 'kv-btns');
        const runNowBtn = mkEl('button', 'kv-btn primary', '⚡ 一键填入');
        runNowBtn.onclick = (e) => {
          e.stopPropagation();
          runAutoLoginTick(true);
        };
        const fillUserBtn = mkEl('button', 'kv-btn', '填账号');
        fillUserBtn.onclick = (e) => {
          e.stopPropagation();
          fillIntoFocusedOrTarget(AUTH.account, '账号', [
            'input#identifierId', 'input[name="identifier"]', 'input[name="email"]',
            'input#email-input', 'input[name="username"]', 'input[type="email"]'
          ]);
        };
        const fillPwdBtn = mkEl('button', 'kv-btn', '填密码');
        fillPwdBtn.onclick = (e) => {
          e.stopPropagation();
          fillIntoFocusedOrTarget(AUTH.password, '密码', [
            'input[type="password"][name="Passwd"]', 'input[type="password"][name="password"]', 'input[type="password"]'
          ]);
        };
        const fill2faBtn = mkEl('button', 'kv-btn', '填2FA');
        fill2faBtn.onclick = (e) => {
          e.stopPropagation();
          const c = computeTotp(secret, Date.now());
          if (!fillOtpCodeOnPage(c)) {
            fillIntoFocusedOrTarget(c, '2FA 验证码', ['input[type="tel"]', 'input[type="text"]']);
          } else {
            setStatus('✅ 已填入 2FA 验证码: ' + c);
          }
        };
        btns.append(runNowBtn, fillUserBtn, fillPwdBtn, fill2faBtn);

        if (AUTH.initialSecretKey && AUTH.initialSecretKey !== AUTH.secretKey) {
          const fillInit2faBtn = mkEl('button', 'kv-btn', '填原2FA');
          fillInit2faBtn.onclick = (e) => {
            e.stopPropagation();
            const c = computeTotp(AUTH.initialSecretKey, Date.now());
            if (!fillOtpCodeOnPage(c)) {
              fillIntoFocusedOrTarget(c, '初始 2FA 验证码', ['input[type="tel"]', 'input[type="text"]']);
            } else {
              setStatus('✅ 已填入初始 2FA 验证码: ' + c);
            }
          };
          btns.appendChild(fillInit2faBtn);
        }

        if (AUTH.recoveryEmail) {
          const fillRecBtn = mkEl('button', 'kv-btn', '填辅助邮箱');
          fillRecBtn.onclick = (e) => {
            e.stopPropagation();
            fillIntoFocusedOrTarget(AUTH.recoveryEmail, '辅助邮箱', [
              'input#knowledge-preregistered-email-response', 'input[name="knowledgePreregisteredEmailResponse"]', 'input[type="email"]'
            ]);
          };
          btns.appendChild(fillRecBtn);
        }

        container.replaceChildren(head, row, statusEl, btns);
      } catch {}
    }

    statusUiUpdater = render;
    render();
    if (capsuleRenderTimer !== null) clearInterval(capsuleRenderTimer);
    capsuleRenderTimer = setInterval(render, 1000);
  }

  let capsuleRenderTimer = null;
  let autologinPollTimer = null;

  function cleanupTimers() {
    if (capsuleRenderTimer !== null) {
      clearInterval(capsuleRenderTimer);
      capsuleRenderTimer = null;
    }
    if (autologinPollTimer !== null) {
      clearInterval(autologinPollTimer);
      autologinPollTimer = null;
    }
  }

  function checkOAuthCallbackPage() {
    const isLoopback = location.hostname === '127.0.0.1' || location.hostname === 'localhost';
    if (!isLoopback) return false;
    // Never auto-close Account Manager's own gateway or Vite dev server
    if (location.port === '28888' || location.port === '5173') return false;

    const hasCode = location.search.includes('code=') || location.search.includes('state=');
    const hasSuccessText = document.body && (
      document.body.innerText.includes('Authentication') ||
      document.body.innerText.includes('Success') ||
      document.body.innerText.includes('Close') ||
      document.body.innerText.includes('成功') ||
      document.body.innerText.includes('关闭')
    );

    if (
      hasCode ||
      (hasSuccessText && !document.querySelector('input[type="password"]'))
    ) {
      if (document.getElementById('kv-oauth-success-banner')) return true;

      const banner = document.createElement('div');
      banner.id = 'kv-oauth-success-banner';
      banner.style.cssText = `
        position: fixed;
        top: 24px;
        left: 50%;
        transform: translateX(-50%);
        z-index: 2147483647;
        background: linear-gradient(135deg, #181825, #1e1e2e);
        color: #cdd6f4;
        padding: 20px 28px;
        border-radius: 16px;
        box-shadow: 0 12px 40px rgba(0,0,0,0.6), 0 0 0 1px rgba(137, 180, 250, 0.4);
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        display: flex;
        align-items: center;
        gap: 16px;
        min-width: 380px;
      `;

      banner.innerHTML = `
        <div style="font-size: 32px; line-height: 1;">🎉</div>
        <div style="flex: 1;">
          <div style="font-weight: 700; color: #89b4fa; font-size: 16px; margin-bottom: 4px;">
            Agy Studio 认证授权成功！
          </div>
          <div style="color: #a6adc8; font-size: 13px; line-height: 1.4;">
            已成功将凭据交接至 Agy Studio，指纹沙箱将在 <b id="kv-countdown-num" style="color: #f9e2af; font-size: 16px; font-weight: bold;">3</b> 秒后安全关闭...
          </div>
        </div>
      `;

      try { document.body.appendChild(banner); } catch {}

      let oauthFinishedReported = false;
      const reportOAuthFinished = () => {
        if (oauthFinishedReported) return;
        oauthFinishedReported = true;
        try {
          const gwPort = Number(AUTH.gatewayPort) || 28888;
          const headers = { 'Content-Type': 'application/json' };
          if (AUTH.gatewayToken) {
            headers['Authorization'] = `Bearer ${AUTH.gatewayToken}`;
          }
          fetch(`http://127.0.0.1:${gwPort}/api/browser_oauth_finished`, {
            method: 'POST',
            headers,
            body: JSON.stringify({
              profile: AUTH.profileCode || 'FP',
              accountId: AUTH.accountId || '',
            }),
          }).catch(() => {});
        } catch {}
      };

      reportOAuthFinished();

      let remain = 3;
      const timer = setInterval(() => {
        remain--;
        const numEl = document.getElementById('kv-countdown-num');
        if (numEl) numEl.textContent = String(remain);
        if (remain <= 0) {
          clearInterval(timer);
          reportOAuthFinished();
          setTimeout(() => {
            window.close();
          }, 300);
        }
      }, 1000);

      return true;
    }
    return false;
  }

  function init() {
    if (checkOAuthCallbackPage()) {
      return;
    }
    ensureMounted = () => {
      try { mountCapsule(); } catch {}
      try {
        if (autoEnabled) {
          runAutoLoginTick(false);
        }
      } catch {}
    };
    ensureMounted();
    if (autologinPollTimer !== null) clearInterval(autologinPollTimer);
    autologinPollTimer = setInterval(ensureMounted, 900);
    window.addEventListener('pagehide', cleanupTimers, { once: true });
    window.addEventListener('beforeunload', cleanupTimers, { once: true });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
