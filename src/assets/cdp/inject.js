(() => {
  // Config will be injected at the top of the file when generated
  const CFG = window.__KV_FP_CONFIG || {
    profileCode: "FP-000",
    vendor: "Google Inc. (NVIDIA)",
    renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 Direct3D11 vs_5_0 ps_5_0, D3D11)",
    cpu: 12,
    memory: 16,
    screenW: 1920,
    screenH: 1080,
    canvasSeed: 123456,
    audioSeed: 654321,
    timezone: "Asia/Taipei",
    locale: "zh-TW",
    languages: ["zh-TW", "zh", "en-US", "en"],
  };

  try {
    // 0. Native Code 伪装包装器：防止检测引擎识别出 JS 篡改源码 (SEC-04, SEC-05)
    const nativeFunctionMap = new WeakMap();
    const origFunctionToString = Function.prototype.toString;

    const proxyHolder = {
      toString() {
        if (typeof this === 'function' && nativeFunctionMap.has(this)) {
          return nativeFunctionMap.get(this);
        }
        return origFunctionToString.call(this);
      }
    };
    const fakeToString = proxyHolder.toString;
    nativeFunctionMap.set(fakeToString, 'function toString() { [native code] }');

    try {
      Object.defineProperty(Function.prototype, 'toString', {
        value: fakeToString,
        writable: true,
        enumerable: false,
        configurable: true,
      });
    } catch (_) {}

    const makeNative = (fn, origFn, customName) => {
      if (typeof fn !== 'function') return fn;
      const name = customName || (origFn ? origFn.name : fn.name) || '';
      const nativeStr = `function ${name}() { [native code] }`;
      nativeFunctionMap.set(fn, nativeStr);
      try {
        Object.defineProperty(fn, 'name', { value: name, configurable: true });
      } catch (_) {}
      if (origFn && typeof origFn.length === 'number') {
        try {
          Object.defineProperty(fn, 'length', { value: origFn.length, configurable: true });
        } catch (_) {}
      }
      return fn;
    };

    const makeGetter = (prop, getterFn) => {
      const holder = {
        get [prop]() {
          return getterFn.apply(this);
        }
      };
      const getter = Object.getOwnPropertyDescriptor(holder, prop).get;
      return makeNative(getter, null, `get ${prop}`);
    };

    const makeMethod = (name, origFn, fn) => {
      const holder = {
        [name](...args) {
          return fn.apply(this, args);
        }
      };
      const method = holder[name];
      return makeNative(method, origFn, name);
    };

    // 1. 硬件指纹防护与原型链伪装 (修复 navigator.hasOwnProperty('webdriver') 泄露反爬缺陷)
    const navProto = (typeof navigator !== 'undefined' &&
      (Object.getPrototypeOf(navigator) ||
        (typeof Navigator !== 'undefined' && Navigator.prototype))) || null;

    const defineNavGetter = (prop, getterFn) => {
      const getter = makeGetter(prop, getterFn);
      if (navProto) {
        try {
          delete navigator[prop];
        } catch (_) {}
        try {
          delete navProto[prop];
        } catch (_) {}
        Object.defineProperty(navProto, prop, {
          get: getter,
          set: undefined,
          enumerable: true,
          configurable: true,
        });
      } else if (typeof navigator !== 'undefined') {
        Object.defineProperty(navigator, prop, {
          get: getter,
          set: undefined,
          enumerable: true,
          configurable: true,
        });
      }
    };

    defineNavGetter('hardwareConcurrency', () => CFG.cpu);
    defineNavGetter('deviceMemory', () => CFG.memory);
    defineNavGetter('webdriver', () => false);

    const screenProto = (typeof screen !== 'undefined' &&
      (Object.getPrototypeOf(screen) ||
        (typeof Screen !== 'undefined' && Screen.prototype))) ||
      (typeof window !== 'undefined' && window.screen && Object.getPrototypeOf(window.screen)) ||
      null;

    const defineScreenGetter = (prop, getterFn) => {
      const getter = makeGetter(prop, getterFn);
      if (screenProto) {
        if (typeof screen !== 'undefined') {
          try { delete screen[prop]; } catch (_) {}
        }
        if (typeof window !== 'undefined' && window.screen) {
          try { delete window.screen[prop]; } catch (_) {}
        }
        Object.defineProperty(screenProto, prop, {
          get: getter,
          set: undefined,
          enumerable: true,
          configurable: true,
        });
      } else if (typeof window !== 'undefined' && window.screen) {
        Object.defineProperty(window.screen, prop, {
          get: getter,
          set: undefined,
          enumerable: true,
          configurable: true,
        });
      }
    };

    if (typeof window !== 'undefined' && window.screen) {
      defineScreenGetter('width', () => CFG.screenW);
      defineScreenGetter('height', () => CFG.screenH);
      defineScreenGetter('availWidth', () => CFG.screenW);
      defineScreenGetter('availHeight', () => CFG.screenH - 40);
    }

    // 2. WebGL 指纹模拟
    const patchWebGL = (proto) => {
      if (!proto || !proto.getParameter) return;
      const origGetParameter = proto.getParameter;
      proto.getParameter = makeMethod('getParameter', origGetParameter, function(param) {
        if (param === 37445) return CFG.vendor;
        if (param === 37446) return CFG.renderer;
        return origGetParameter.apply(this, arguments);
      });
    };
    if (window.WebGLRenderingContext) patchWebGL(WebGLRenderingContext.prototype);
    if (window.WebGL2RenderingContext) patchWebGL(WebGL2RenderingContext.prototype);

    // 3. Canvas 噪点防护与 Native Code 包装
    if (typeof CanvasRenderingContext2D !== 'undefined' &&
        CanvasRenderingContext2D.prototype.getImageData) {
      const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
      CanvasRenderingContext2D.prototype.getImageData = makeMethod(
        'getImageData',
        origGetImageData,
        function(x, y, w, h) {
          const imgData = origGetImageData.apply(this, arguments);
          if (imgData && imgData.data && imgData.data.length >= 16) {
            const delta = (CFG.canvasSeed % 3) + 1;
            const idx = (CFG.canvasSeed % 12);
            imgData.data[idx] = (imgData.data[idx] + delta) & 255;
          }
          return imgData;
        }
      );

      if (typeof HTMLCanvasElement !== 'undefined' && HTMLCanvasElement.prototype.toDataURL) {
        const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
        HTMLCanvasElement.prototype.toDataURL = makeMethod(
          'toDataURL',
          origToDataURL,
          function() {
            try {
              const ctx = this.getContext('2d');
              if (ctx && this.width > 0 && this.height > 0) {
                const px = origGetImageData.call(ctx, 0, 0, 1, 1);
                px.data[0] = (px.data[0] ^ (CFG.canvasSeed & 3)) & 255;
                ctx.putImageData(px, 0, 0);
              }
            } catch (_) {}
            return origToDataURL.apply(this, arguments);
          }
        );
      }
    }

    // 4. AudioContext 噪点防护
    if (window.AudioBuffer && AudioBuffer.prototype.getChannelData) {
      const origGetChannelData = AudioBuffer.prototype.getChannelData;
      AudioBuffer.prototype.getChannelData = makeMethod(
        'getChannelData',
        origGetChannelData,
        function() {
          const data = origGetChannelData.apply(this, arguments);
          if (data && data.length > 10) {
            const offset = ((CFG.audioSeed % 97) + 1) * 1e-7;
            data[0] = data[0] + offset;
          }
          return data;
        }
      );
    }

    // 5. WebRTC 深度防泄漏拦截（杜绝真实物理公网 IP 与局域网 IP 被 STUN 探测穿透）
    if (typeof window.RTCPeerConnection !== 'undefined') {
      const OrigPeerConnection = window.RTCPeerConnection;

      const WrappedPeerConnection = function(configuration, constraints) {
        // 如果网页传入 STUN/TURN 服务器，进行安全脱敏过滤
        let safeConfig = configuration;
        if (configuration && configuration.iceServers) {
          safeConfig = Object.assign({}, configuration, {
            iceServers: [] // 阻断直连公网 STUN 服务
          });
        }
        const pc = new OrigPeerConnection(safeConfig, constraints);

        // 劫持 addEventListener('icecandidate')
        const origAddEventListener = pc.addEventListener.bind(pc);
        pc.addEventListener = makeNative(function(type, listener, options) {
          if (type === 'icecandidate') {
            const wrappedListener = function(event) {
              if (event && event.candidate) {
                const rawCand = event.candidate.candidate || '';
                // 阻断包含物理 IPv4 或 IPv6 的 ICE Candidate 泄露
                if (/\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b/.test(rawCand) || /:[0-9a-fA-F:]{3,}/.test(rawCand)) {
                  return;
                }
              }
              return listener.apply(this, arguments);
            };
            return origAddEventListener(type, wrappedListener, options);
          }
          return origAddEventListener(type, listener, options);
        }, pc.addEventListener, 'addEventListener');

        // 劫持 onicecandidate 属性设置器
        let _onicecandidate = null;
        Object.defineProperty(pc, 'onicecandidate', {
          get: makeGetter('onicecandidate', () => _onicecandidate),
          set: (handler) => {
            if (typeof handler === 'function') {
              _onicecandidate = function(event) {
                if (event && event.candidate) {
                  const rawCand = event.candidate.candidate || '';
                  if (/\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b/.test(rawCand) || /:[0-9a-fA-F:]{3,}/.test(rawCand)) {
                    return; // 发现真实 IP 候选者，直接拦截吞没
                  }
                }
                return handler.apply(this, arguments);
              };
            } else {
              _onicecandidate = null;
            }
          },
          configurable: true,
          enumerable: true
        });

        const cleanSdp = (sdp) => {
          if (!sdp) return sdp;
          return sdp
            .replace(/a=candidate:.+\r\n/g, '')
            .replace(/c=IN IP[46] [^\r\n]+/g, 'c=IN IP4 0.0.0.0');
        };

        // 劫持 createOffer 返回的 SDP
        const origCreateOffer = pc.createOffer.bind(pc);
        pc.createOffer = makeMethod('createOffer', pc.createOffer, function(options) {
          return origCreateOffer(options).then(offer => {
            if (offer && offer.sdp) {
              offer.sdp = cleanSdp(offer.sdp);
            }
            return offer;
          });
        });

        if (pc.createAnswer) {
          const origCreateAnswer = pc.createAnswer.bind(pc);
          pc.createAnswer = makeMethod('createAnswer', pc.createAnswer, function(options) {
            return origCreateAnswer(options).then(answer => {
              if (answer && answer.sdp) {
                answer.sdp = cleanSdp(answer.sdp);
              }
              return answer;
            });
          });
        }

        return pc;
      };

      WrappedPeerConnection.prototype = OrigPeerConnection.prototype;
      try {
        OrigPeerConnection.prototype.constructor = WrappedPeerConnection;
      } catch (_) {}
      makeNative(WrappedPeerConnection, OrigPeerConnection, 'RTCPeerConnection');
      window.RTCPeerConnection = WrappedPeerConnection;
      if (window.webkitRTCPeerConnection) {
        window.webkitRTCPeerConnection = WrappedPeerConnection;
      }
    }

    // 6. 时区、语言与区域格式对齐 (消除 Deviation 偏差评分)
    const targetTz = CFG.timezone || "Asia/Taipei";
    const targetLocale = CFG.locale || "zh-TW";
    const targetLanguages = CFG.languages || ["zh-TW", "zh", "en-US", "en"];

    // 对齐 Intl.DateTimeFormat
    if (typeof Intl !== 'undefined' && Intl.DateTimeFormat) {
      const OrigDateTimeFormat = Intl.DateTimeFormat;
      Intl.DateTimeFormat = makeNative(function(locales, options) {
        const opts = Object.assign({}, options);
        if (!opts.timeZone) {
          opts.timeZone = targetTz;
        }
        return new OrigDateTimeFormat(locales || targetLocale, opts);
      }, OrigDateTimeFormat, 'DateTimeFormat');
      Intl.DateTimeFormat.prototype = OrigDateTimeFormat.prototype;
      try {
        OrigDateTimeFormat.prototype.constructor = Intl.DateTimeFormat;
      } catch (_) {}
      Intl.DateTimeFormat.supportedLocalesOf = OrigDateTimeFormat.supportedLocalesOf;

      const origResolved = OrigDateTimeFormat.prototype.resolvedOptions;
      OrigDateTimeFormat.prototype.resolvedOptions = makeMethod(
        'resolvedOptions',
        origResolved,
        function() {
          const res = origResolved.call(this);
          res.timeZone = targetTz;
          if (!res.locale || res.locale.startsWith('zh-CN')) {
            res.locale = targetLocale;
          }
          return res;
        }
      );
    }

    // 对齐 navigator.language 与 navigator.languages (挂载于原型链)
    defineNavGetter('language', () => targetLocale);
    defineNavGetter('languages', () => Object.freeze(targetLanguages));

  } catch (_) {}
})();
