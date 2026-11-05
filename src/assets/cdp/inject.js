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
      const pcListenerMap = new WeakMap();
      const rawOnIceCandidateMap = new WeakMap();

      const WrappedPeerConnection = function(configuration, constraints) {
        if (!new.target) {
          throw new TypeError("Failed to construct 'RTCPeerConnection': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
        }

        // 如果网页传入 STUN/TURN 服务器，进行安全脱敏过滤
        let safeConfig = configuration;
        if (configuration && configuration.iceServers) {
          safeConfig = Object.assign({}, configuration, {
            iceServers: [] // 阻断直连公网 STUN 服务
          });
        }
        const pc = new OrigPeerConnection(safeConfig, constraints);

        // 劫持 addEventListener 与 removeEventListener
        if (pc.addEventListener) {
          const origAddEventListener = pc.addEventListener;
          pc.addEventListener = makeMethod('addEventListener', origAddEventListener, function(type, listener, options) {
            if (type === 'icecandidate' && typeof listener === 'function') {
              let lMap = pcListenerMap.get(this);
              if (!lMap) {
                lMap = new WeakMap();
                pcListenerMap.set(this, lMap);
              }
              let wrapped = lMap.get(listener);
              if (!wrapped) {
                wrapped = function(event) {
                  if (event && event.candidate) {
                    const rawCand = event.candidate.candidate || '';
                    if (/\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b/.test(rawCand) || /:[0-9a-fA-F:]{3,}/.test(rawCand)) {
                      return;
                    }
                  }
                  return listener.apply(this, arguments);
                };
                lMap.set(listener, wrapped);
              }
              return origAddEventListener.call(this, type, wrapped, options);
            }
            return origAddEventListener.call(this, type, listener, options);
          });
        }

        if (pc.removeEventListener) {
          const origRemoveEventListener = pc.removeEventListener;
          pc.removeEventListener = makeMethod('removeEventListener', origRemoveEventListener, function(type, listener, options) {
            if (type === 'icecandidate' && typeof listener === 'function') {
              const lMap = pcListenerMap.get(this);
              const target = (lMap && lMap.get(listener)) || listener;
              return origRemoveEventListener.call(this, type, target, options);
            }
            return origRemoveEventListener.call(this, type, listener, options);
          });
        }

        // 劫持 onicecandidate 属性设置器 (通过 WeakMap 存储原始引用，彻底杜绝源码泄漏)
        const origOnIceCandidateDesc = Object.getOwnPropertyDescriptor(OrigPeerConnection.prototype, 'onicecandidate')
          || Object.getOwnPropertyDescriptor(pc, 'onicecandidate');

        const onIceCandidateHolder = {
          get onicecandidate() {
            return rawOnIceCandidateMap.get(this) || null;
          },
          set onicecandidate(handler) {
            if (typeof handler === 'function') {
              rawOnIceCandidateMap.set(this, handler);
              const wrapped = function(event) {
                if (event && event.candidate) {
                  const rawCand = event.candidate.candidate || '';
                  if (/\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b/.test(rawCand) || /:[0-9a-fA-F:]{3,}/.test(rawCand)) {
                    return;
                  }
                }
                return handler.apply(this, arguments);
              };
              if (origOnIceCandidateDesc && origOnIceCandidateDesc.set) {
                origOnIceCandidateDesc.set.call(this, wrapped);
              }
            } else {
              rawOnIceCandidateMap.delete(this);
              if (origOnIceCandidateDesc && origOnIceCandidateDesc.set) {
                origOnIceCandidateDesc.set.call(this, null);
              }
            }
          }
        };

        const onIceCandidateDesc = Object.getOwnPropertyDescriptor(onIceCandidateHolder, 'onicecandidate');
        makeNative(onIceCandidateDesc.get, origOnIceCandidateDesc ? origOnIceCandidateDesc.get : null, 'get onicecandidate');
        makeNative(onIceCandidateDesc.set, origOnIceCandidateDesc ? origOnIceCandidateDesc.set : null, 'set onicecandidate');

        Object.defineProperty(pc, 'onicecandidate', {
          get: onIceCandidateDesc.get,
          set: onIceCandidateDesc.set,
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
        if (pc.createOffer) {
          const origCreateOffer = pc.createOffer;
          pc.createOffer = makeMethod('createOffer', origCreateOffer, function(options) {
            return origCreateOffer.call(this, options).then(offer => {
              if (offer && offer.sdp) {
                offer.sdp = cleanSdp(offer.sdp);
              }
              return offer;
            });
          });
        }

        if (pc.createAnswer) {
          const origCreateAnswer = pc.createAnswer;
          pc.createAnswer = makeMethod('createAnswer', origCreateAnswer, function(options) {
            return origCreateAnswer.call(this, options).then(answer => {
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
      Object.setPrototypeOf(WrappedPeerConnection, OrigPeerConnection);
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

    const OrigDateTimeFormat = typeof Intl !== 'undefined' ? Intl.DateTimeFormat : null;

    // 对齐 Intl.DateTimeFormat
    if (OrigDateTimeFormat) {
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

    // Windows 平台时区全链路对齐与 Date 裂痕修复 (SEC-07)
    const getTimezoneOffsetFor = (date, tz) => {
      try {
        if (OrigDateTimeFormat) {
          const formatter = new OrigDateTimeFormat('en-US', {
            timeZone: tz,
            year: 'numeric',
            month: 'numeric',
            day: 'numeric',
            hour: 'numeric',
            minute: 'numeric',
            second: 'numeric',
            hourCycle: 'h23'
          });
          if (typeof formatter.formatToParts === 'function') {
            const parts = formatter.formatToParts(date);
            const map = {};
            for (let i = 0; i < parts.length; i++) {
              map[parts[i].type] = parts[i].value;
            }
            const asUtc = Date.UTC(
              parseInt(map.year, 10),
              parseInt(map.month, 10) - 1,
              parseInt(map.day, 10),
              parseInt(map.hour, 10),
              parseInt(map.minute, 10),
              parseInt(map.second, 10)
            );
            return Math.round((date.getTime() - asUtc) / 60000);
          }
        }
      } catch (_) {}
      return 0;
    };

    const formatDateString = (date, tz, timeOnly) => {
      try {
        if (OrigDateTimeFormat) {
          const formatter = new OrigDateTimeFormat('en-US', {
            timeZone: tz,
            weekday: 'short',
            year: 'numeric',
            month: 'short',
            day: '2-digit',
            hour: '2-digit',
            minute: '2-digit',
            second: '2-digit',
            hourCycle: 'h23',
            timeZoneName: 'long'
          });
          if (typeof formatter.formatToParts === 'function') {
            const parts = formatter.formatToParts(date);
            const map = {};
            for (let i = 0; i < parts.length; i++) {
              map[parts[i].type] = parts[i].value;
            }
            const offsetMin = getTimezoneOffsetFor(date, tz);
            const sign = offsetMin <= 0 ? '+' : '-';
            const absMin = Math.abs(offsetMin);
            const hh = String(Math.floor(absMin / 60)).padStart(2, '0');
            const mm = String(absMin % 60).padStart(2, '0');
            const offsetStr = 'GMT' + sign + hh + mm;
            const tzName = map.timeZoneName || tz;
            const timeStr = map.hour + ':' + map.minute + ':' + map.second + ' ' + offsetStr + ' (' + tzName + ')';
            if (timeOnly) {
              return timeStr;
            }
            return map.weekday + ' ' + map.month + ' ' + map.day + ' ' + map.year + ' ' + timeStr;
          }
        }
      } catch (_) {}
      return timeOnly ? origToTimeString.call(date) : origToString.call(date);
    };

    if (typeof Date !== 'undefined' && Date.prototype) {
      const origGetTimezoneOffset = Date.prototype.getTimezoneOffset;
      const origToString = Date.prototype.toString;
      const origToTimeString = Date.prototype.toTimeString;

      Date.prototype.getTimezoneOffset = makeMethod(
        'getTimezoneOffset',
        origGetTimezoneOffset,
        function() {
          const orig = origGetTimezoneOffset.call(this);
          if (isNaN(orig)) return orig;
          return getTimezoneOffsetFor(this, targetTz);
        }
      );

      Date.prototype.toString = makeMethod(
        'toString',
        origToString,
        function() {
          if (isNaN(this.getTime())) {
            return origToString.call(this);
          }
          return formatDateString(this, targetTz, false);
        }
      );

      Date.prototype.toTimeString = makeMethod(
        'toTimeString',
        origToTimeString,
        function() {
          if (isNaN(this.getTime())) {
            return origToTimeString.call(this);
          }
          return formatDateString(this, targetTz, true);
        }
      );
    }

    // 对齐 navigator.language 与 navigator.languages (挂载于原型链)
    defineNavGetter('language', () => targetLocale);
    defineNavGetter('languages', () => Object.freeze(targetLanguages));

  } catch (_) {}
})();
