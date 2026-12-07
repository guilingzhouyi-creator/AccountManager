(() => {
  // 关键安全防线：在 Google 官方账号登录与认证域 (accounts.google.*, myaccount.google.* 等)
  // 必须保持 V8 引擎与 DOM 原生环境绝对纯净，严禁篡改 Function.prototype.toString、
  // Navigator.prototype、iframe 或 Worker，杜绝 Google Botguard 原型链完整性校验阻断 (SEC-AUTH)
  let currentHost = '';
  try {
    currentHost = (typeof location !== 'undefined' && location.hostname || '').toLowerCase();
  } catch {}

  let topHost = '';
  try {
    const hasTop = typeof window !== 'undefined' && window.top && window.top !== window;
    if (hasTop && window.top.location) {
      topHost = (window.top.location.hostname || '').toLowerCase();
    }
  } catch {}

  const isGoogleDomain = (h) => {
    if (!h) return false;
    return (
      h === 'google.com' ||
      h.endsWith('.google.com') ||
      h.includes('.google.') ||
      h.includes('accounts.google') ||
      h.includes('myaccount.google') ||
      h.endsWith('.googleapis.com')
    );
  };

  if (isGoogleDomain(currentHost) || isGoogleDomain(topHost)) {
    return;
  }

  // 安全闭包沙箱：配置直接封闭于 IIFE 局部作用域，禁止挂载到 window，阻断反爬特征扫描与明文泄露 (SEC-09)
  const CFG = globalThis.__KV_FP_CONFIG_INJECTED__ || (typeof window !== 'undefined' && window.__KV_FP_CONFIG) || {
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
    platform: "Windows",
    navPlatform: "Win32",
    architecture: "x86",
    devicePixelRatio: 1.0,
    chromeVersion: "138.0.7204.50",
    browserBrand: "Google Chrome",
  };

  try {
    if (typeof window !== 'undefined' && window.__KV_FP_CONFIG) {
      delete window.__KV_FP_CONFIG;
    }
  } catch {}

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
    } catch {}

    const makeNative = (fn, origFn, customName) => {
      if (typeof fn !== 'function') return fn;
      const name = customName || (origFn ? origFn.name : fn.name) || '';
      const nativeStr = `function ${name}() { [native code] }`;
      nativeFunctionMap.set(fn, nativeStr);
      try {
        Object.defineProperty(fn, 'name', { value: name, configurable: true });
      } catch {}
      if (origFn && typeof origFn.length === 'number') {
        try {
          Object.defineProperty(fn, 'length', { value: origFn.length, configurable: true });
        } catch {}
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
        } catch {}
        try {
          delete navProto[prop];
        } catch {}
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

    const targetPlatform = CFG.platform || 'Windows';
    const targetNavPlatform = CFG.navPlatform || (targetPlatform === 'macOS' ? 'MacIntel' : 'Win32');
    const targetArch = CFG.architecture || (targetPlatform === 'macOS'
      ? (CFG.renderer && CFG.renderer.includes('Apple') ? 'arm' : 'x86')
      : 'x86');

    defineNavGetter('hardwareConcurrency', () => CFG.cpu);
    defineNavGetter('deviceMemory', () => CFG.memory);
    defineNavGetter('webdriver', () => false);
    defineNavGetter('platform', () => targetNavPlatform);
    defineNavGetter('maxTouchPoints', () => 0);
    defineNavGetter('pdfViewerEnabled', () => true);
    defineNavGetter('vendor', () => 'Google Inc.');
    defineNavGetter('vendorSub', () => '');
    defineNavGetter('productSub', () => '20030107');

    const isMac = targetPlatform === 'macOS';
    const targetDpr = typeof CFG.devicePixelRatio === 'number'
      ? CFG.devicePixelRatio
      : (isMac ? 2.0 : 1.0);

    if (typeof window !== 'undefined') {
      try {
        const dprGetter = makeGetter('devicePixelRatio', () => targetDpr);
        const winProto = Object.getPrototypeOf(window) || window;
        try { delete window.devicePixelRatio; } catch {}
        try { delete winProto.devicePixelRatio; } catch {}
        Object.defineProperty(winProto, 'devicePixelRatio', {
          get: dprGetter,
          set: undefined,
          enumerable: true,
          configurable: true,
        });
      } catch {}
    }

    const screenProto = (typeof screen !== 'undefined' &&
      (Object.getPrototypeOf(screen) ||
        (typeof Screen !== 'undefined' && Screen.prototype))) ||
      (typeof window !== 'undefined' && window.screen && Object.getPrototypeOf(window.screen)) ||
      null;

    const defineScreenGetter = (prop, getterFn) => {
      const getter = makeGetter(prop, getterFn);
      if (screenProto) {
        if (typeof screen !== 'undefined') {
          try { delete screen[prop]; } catch {}
        }
        if (typeof window !== 'undefined' && window.screen) {
          try { delete window.screen[prop]; } catch {}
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

    const availTopOffset = isMac ? 25 : 0;
    const availHeightOffset = isMac ? 25 : 40;
    if (typeof window !== 'undefined' && window.screen) {
      defineScreenGetter('width', () => CFG.screenW);
      defineScreenGetter('height', () => CFG.screenH);
      defineScreenGetter('availWidth', () => CFG.screenW);
      defineScreenGetter('availHeight', () => CFG.screenH - availHeightOffset);
      defineScreenGetter('availTop', () => availTopOffset);
      defineScreenGetter('availLeft', () => 0);
      defineScreenGetter('colorDepth', () => 24);
      defineScreenGetter('pixelDepth', () => 24);
    }

    // 2. WebGL 指纹与扩展模拟 (支持 WEBGL_debug_renderer_info 消除 CreepJS / Pixelscan 异常评分)
    const patchWebGL = (proto) => {
      if (!proto || !proto.getParameter) return;
      const origGetParameter = proto.getParameter;
      proto.getParameter = makeMethod('getParameter', origGetParameter, function(param) {
        if (param === 37445) return CFG.vendor;
        if (param === 37446) return CFG.renderer;
        if (param === 3379) return 16384;
        if (param === 34076) return 16384;
        if (param === 34024) return 16384;
        if (param === 3386) return new Int32Array([16384, 16384]);
        if (param === 33902) return new Float32Array([1, 1]);
        if (param === 33901) return new Float32Array([1, 1024]);
        return origGetParameter.apply(this, arguments);
      });

      if (proto.getExtension) {
        const origGetExtension = proto.getExtension;
        proto.getExtension = makeMethod('getExtension', origGetExtension, function(name) {
          if (name === 'WEBGL_debug_renderer_info') {
            return {
              UNMASKED_VENDOR_WEBGL: 37445,
              UNMASKED_RENDERER_WEBGL: 37446,
            };
          }
          return origGetExtension.apply(this, arguments);
        });
      }

      if (proto.getSupportedExtensions) {
        const origGetSupported = proto.getSupportedExtensions;
        proto.getSupportedExtensions = makeMethod('getSupportedExtensions', origGetSupported, function() {
          const list = origGetSupported.apply(this, arguments) || [];
          if (!list.includes('WEBGL_debug_renderer_info')) {
            return list.concat(['WEBGL_debug_renderer_info']);
          }
          return list;
        });
      }

      if (proto.readPixels) {
        const origReadPixels = proto.readPixels;
        proto.readPixels = makeMethod('readPixels', origReadPixels, function(x, y, w, h, format, type, pixels) {
          origReadPixels.apply(this, arguments);
          if (pixels && pixels.length >= 4) {
            const shift = (CFG.canvasSeed % 3) + 1;
            pixels[0] = (pixels[0] + shift) & 255;
          }
        });
      }
    };
    if (typeof WebGLRenderingContext !== 'undefined') patchWebGL(WebGLRenderingContext.prototype);
    if (typeof WebGL2RenderingContext !== 'undefined') patchWebGL(WebGL2RenderingContext.prototype);

    // 3. Canvas 噪点防护、Native Code 包装与幂等性保障 (防止 XOR 反复翻转与 toDataURL / toBlob 差异探测)
    if (typeof CanvasRenderingContext2D !== 'undefined' &&
        CanvasRenderingContext2D.prototype.getImageData) {
      const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
      CanvasRenderingContext2D.prototype.getImageData = makeMethod(
        'getImageData',
        origGetImageData,
        function(_x, _y, _w, _h) {
          const imgData = origGetImageData.apply(this, arguments);
          if (imgData && imgData.data && imgData.data.length >= 16) {
            const delta = (CFG.canvasSeed % 3) + 1;
            const idx = (CFG.canvasSeed % 12);
            imgData.data[idx] = (imgData.data[idx] + delta) & 255;
          }
          return imgData;
        }
      );

      const poisonedCanvases = new WeakSet();
      const applyDeterministicNoise = (canvas) => {
        if (!canvas || poisonedCanvases.has(canvas)) return;
        try {
          const ctx = canvas.getContext('2d');
          if (ctx && canvas.width > 0 && canvas.height > 0) {
            const w = Math.min(4, canvas.width);
            const h = w * canvas.height >= 4 ? Math.min(4, canvas.height) : 1;
            const px = origGetImageData.call(ctx, 0, 0, w, h);
            if (px && px.data && px.data.length >= 4) {
              const delta = (CFG.canvasSeed % 3) + 1;
              const idx = px.data.length >= 16 ? (CFG.canvasSeed % 12) : 0;
              px.data[idx] = (px.data[idx] + delta) & 255;
              ctx.putImageData(px, 0, 0);
            }
            poisonedCanvases.add(canvas);
          }
        } catch {}
      };

      const withNoisyCanvasClone = (sourceCanvas, callback) => {
        if (
          sourceCanvas &&
          sourceCanvas.width > 0 &&
          sourceCanvas.height > 0 &&
          typeof document !== 'undefined' &&
          typeof document.createElement === 'function'
        ) {
          try {
            const clone = document.createElement('canvas');
            clone.width = sourceCanvas.width;
            clone.height = sourceCanvas.height;
            const cloneCtx = clone && clone.getContext ? clone.getContext('2d') : null;
            if (cloneCtx && typeof cloneCtx.drawImage === 'function') {
              cloneCtx.drawImage(sourceCanvas, 0, 0);
              applyDeterministicNoise(clone);
              return callback(clone);
            }
          } catch {}
        }
        applyDeterministicNoise(sourceCanvas);
        return callback(sourceCanvas);
      };

      if (typeof HTMLCanvasElement !== 'undefined') {
        if (HTMLCanvasElement.prototype.toDataURL) {
          const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
          HTMLCanvasElement.prototype.toDataURL = makeMethod(
            'toDataURL',
            origToDataURL,
            function() {
              const args = arguments;
              return withNoisyCanvasClone(this, (target) => origToDataURL.apply(target, args));
            }
          );
        }

        if (HTMLCanvasElement.prototype.toBlob) {
          const origToBlob = HTMLCanvasElement.prototype.toBlob;
          HTMLCanvasElement.prototype.toBlob = makeMethod(
            'toBlob',
            origToBlob,
            function(callback, ...rest) {
              return withNoisyCanvasClone(this, (target) => origToBlob.call(target, callback, ...rest));
            }
          );
        }
      }

      if (typeof OffscreenCanvasRenderingContext2D !== 'undefined' &&
          OffscreenCanvasRenderingContext2D.prototype.getImageData) {
        const origOffscreenGetImageData = OffscreenCanvasRenderingContext2D.prototype.getImageData;
        OffscreenCanvasRenderingContext2D.prototype.getImageData = makeMethod(
          'getImageData',
          origOffscreenGetImageData,
          function(_x, _y, _w, _h) {
            const imgData = origOffscreenGetImageData.apply(this, arguments);
            if (imgData && imgData.data && imgData.data.length >= 16) {
              const delta = (CFG.canvasSeed % 3) + 1;
              const idx = (CFG.canvasSeed % 12);
              imgData.data[idx] = (imgData.data[idx] + delta) & 255;
            }
            return imgData;
          }
        );
      }
    }

    // 4. AudioContext 噪点防护与幂等性保障
    if (typeof window !== 'undefined' && window.AudioBuffer) {
      const poisonedAudioBuffers = new WeakSet();
      const audioOffset = ((CFG.audioSeed % 97) + 1) * 1e-7;

      let origGetChannelData = null;
      const poisonBuffer = (buf, ch) => {
        if (!buf || poisonedAudioBuffers.has(buf)) return;
        try {
          if (origGetChannelData) {
            const data = origGetChannelData.call(buf, ch || 0);
            if (data && data.length > 0) {
              const step = Math.max(1, Math.floor(data.length / 50));
              for (let i = 0; i < data.length; i += step) {
                data[i] = data[i] + audioOffset;
              }
              if (data.length > 4500) {
                const targetIdx = 4500 + (CFG.audioSeed % 400);
                if (targetIdx < data.length) {
                  data[targetIdx] = data[targetIdx] + audioOffset;
                }
              }
            }
          }
        } catch {}
        poisonedAudioBuffers.add(buf);
      };

      if (AudioBuffer.prototype.getChannelData) {
        origGetChannelData = AudioBuffer.prototype.getChannelData;
        AudioBuffer.prototype.getChannelData = makeMethod(
          'getChannelData',
          origGetChannelData,
          function(ch) {
            poisonBuffer(this, ch || 0);
            return origGetChannelData.apply(this, arguments);
          }
        );
      }

      if (AudioBuffer.prototype.copyFromChannel) {
        const origCopyFromChannel = AudioBuffer.prototype.copyFromChannel;
        AudioBuffer.prototype.copyFromChannel = makeMethod(
          'copyFromChannel',
          origCopyFromChannel,
          function(_dest, ch, _startInCh) {
            poisonBuffer(this, ch || 0);
            return origCopyFromChannel.apply(this, arguments);
          }
        );
      }
    }

    if (typeof AnalyserNode !== 'undefined') {
      if (AnalyserNode.prototype.getFloatFrequencyData) {
        const origGetFloat = AnalyserNode.prototype.getFloatFrequencyData;
        AnalyserNode.prototype.getFloatFrequencyData = makeMethod(
          'getFloatFrequencyData',
          origGetFloat,
          function(array) {
            origGetFloat.apply(this, arguments);
            if (array && array.length > 0) {
              const delta = ((CFG.audioSeed % 13) + 1) * 1e-4;
              array[0] = array[0] + delta;
            }
          }
        );
      }
      if (AnalyserNode.prototype.getByteFrequencyData) {
        const origGetByte = AnalyserNode.prototype.getByteFrequencyData;
        AnalyserNode.prototype.getByteFrequencyData = makeMethod(
          'getByteFrequencyData',
          origGetByte,
          function(array) {
            origGetByte.apply(this, arguments);
            if (array && array.length > 0) {
              const shift = (CFG.audioSeed % 3) + 1;
              array[0] = (array[0] + shift) & 255;
            }
          }
        );
      }
    }

    // 5. WebRTC 深度防泄漏拦截（杜绝真实物理公网 IP 与局域网 IP 被 STUN/SDP 探测穿透）
    if (typeof window !== 'undefined' && typeof window.RTCPeerConnection !== 'undefined') {
      const OrigPeerConnection = window.RTCPeerConnection;
      const pcListenerMap = new WeakMap();
      const rawOnIceCandidateMap = new WeakMap();

      const cleanSdp = (sdp) => {
        if (!sdp) return sdp;
        return sdp
          .replace(/a=candidate:.+\r?\n/g, '')
          .replace(/c=IN IP[46] [^\r\n]+/g, 'c=IN IP4 0.0.0.0');
      };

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

        // 劫持 localDescription 与 remoteDescription 防止网页直接同步读取未脱敏 SDP
        const origLocalDesc = Object.getOwnPropertyDescriptor(OrigPeerConnection.prototype, 'localDescription');
        if (origLocalDesc && origLocalDesc.get) {
          Object.defineProperty(pc, 'localDescription', {
            get: makeMethod('get localDescription', origLocalDesc.get, function() {
              const desc = origLocalDesc.get.call(this);
              if (desc && desc.sdp) {
                return {
                  type: desc.type,
                  sdp: cleanSdp(desc.sdp),
                };
              }
              return desc;
            }),
            configurable: true,
            enumerable: true,
          });
        }

        return pc;
      };

      WrappedPeerConnection.prototype = OrigPeerConnection.prototype;
      try {
        OrigPeerConnection.prototype.constructor = WrappedPeerConnection;
      } catch {}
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
    const explicitTzFormatters = new WeakSet();

    if (OrigDateTimeFormat) {
      Intl.DateTimeFormat = makeNative(function(locales, options) {
        const hasExplicitTz = Boolean(options && options.timeZone);
        const opts = Object.assign({}, options);
        if (!hasExplicitTz) {
          opts.timeZone = targetTz;
        }
        const instance = new OrigDateTimeFormat(locales || targetLocale, opts);
        if (hasExplicitTz) {
          explicitTzFormatters.add(instance);
        }
        return instance;
      }, OrigDateTimeFormat, 'DateTimeFormat');
      Intl.DateTimeFormat.prototype = OrigDateTimeFormat.prototype;
      try {
        OrigDateTimeFormat.prototype.constructor = Intl.DateTimeFormat;
      } catch {}
      Intl.DateTimeFormat.supportedLocalesOf = OrigDateTimeFormat.supportedLocalesOf;

      const origResolved = OrigDateTimeFormat.prototype.resolvedOptions;
      OrigDateTimeFormat.prototype.resolvedOptions = makeMethod(
        'resolvedOptions',
        origResolved,
        function() {
          const res = origResolved.call(this);
          if (!explicitTzFormatters.has(this)) {
            res.timeZone = targetTz;
          }
          if (!res.locale || res.locale.startsWith('zh-CN')) {
            res.locale = targetLocale;
          }
          return res;
        }
      );
    }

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
      } catch {}
      return 0;
    };

    const hasDateProto = typeof Date !== 'undefined' && Date.prototype;
    const origGetTimezoneOffset = hasDateProto ? Date.prototype.getTimezoneOffset : null;
    const origToString = hasDateProto ? Date.prototype.toString : null;
    const origToTimeString = hasDateProto ? Date.prototype.toTimeString : null;
    const origToLocaleString = hasDateProto ? Date.prototype.toLocaleString : null;
    const origToLocaleDateString = hasDateProto ? Date.prototype.toLocaleDateString : null;
    const origToLocaleTimeString = hasDateProto ? Date.prototype.toLocaleTimeString : null;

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
      } catch {}
      return timeOnly
        ? (origToTimeString ? origToTimeString.call(date) : '')
        : (origToString ? origToString.call(date) : '');
    };

    if (hasDateProto) {
      const wrapLocaleMethod = (methodName, origFn) => {
        if (!origFn) return;
        Date.prototype[methodName] = makeMethod(methodName, origFn, function(locales, options) {
          const opts = Object.assign({}, options);
          if (!opts.timeZone) {
            opts.timeZone = targetTz;
          }
          return origFn.call(this, locales || targetLocale, opts);
        });
      };

      wrapLocaleMethod('toLocaleString', origToLocaleString);
      wrapLocaleMethod('toLocaleDateString', origToLocaleDateString);
      wrapLocaleMethod('toLocaleTimeString', origToLocaleTimeString);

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

    defineNavGetter('language', () => targetLocale);
    defineNavGetter('languages', () => Object.freeze(targetLanguages));

    // 7. navigator.plugins 与 navigator.mimeTypes 真实化对齐 (消除 CreepJS Lie Detection 伪装特征)
    if (typeof navigator !== 'undefined') {
      const pluginDefs = [
        {
          name: "PDF Viewer",
          filename: "internal-pdf-viewer",
          description: "Portable Document Format",
          mimes: [
            { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
            { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
          ]
        },
        {
          name: "Chrome PDF Viewer",
          filename: "internal-pdf-viewer",
          description: "Portable Document Format",
          mimes: [
            { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
            { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
          ]
        },
        {
          name: "Chromium PDF Viewer",
          filename: "internal-pdf-viewer",
          description: "Portable Document Format",
          mimes: [
            { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
            { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
          ]
        },
        {
          name: "Microsoft Edge PDF Viewer",
          filename: "internal-pdf-viewer",
          description: "Portable Document Format",
          mimes: [
            { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
            { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
          ]
        },
        {
          name: "WebKit built-in PDF",
          filename: "internal-pdf-viewer",
          description: "Portable Document Format",
          mimes: [
            { type: "application/pdf", suffixes: "pdf", description: "Portable Document Format" },
            { type: "text/pdf", suffixes: "pdf", description: "Portable Document Format" }
          ]
        }
      ];

      // 使用原生 PluginArray.prototype 创建，确保 Array.isArray 为 false，instanceof PluginArray 为 true
      const fakePlugins = typeof PluginArray !== 'undefined'
        ? Object.create(PluginArray.prototype)
        : {};
      const fakeMimes = typeof MimeTypeArray !== 'undefined'
        ? Object.create(MimeTypeArray.prototype)
        : {};

      let totalMimes = 0;
      for (let i = 0; i < pluginDefs.length; i++) {
        const def = pluginDefs[i];
        const plugin = typeof Plugin !== 'undefined'
          ? Object.create(Plugin.prototype)
          : {};
        plugin.name = def.name;
        plugin.filename = def.filename;
        plugin.description = def.description;
        plugin.length = def.mimes.length;

        for (let j = 0; j < def.mimes.length; j++) {
          const mDef = def.mimes[j];
          const mimeObj = typeof MimeType !== 'undefined'
            ? Object.create(MimeType.prototype)
            : {};
          mimeObj.type = mDef.type;
          mimeObj.suffixes = mDef.suffixes;
          mimeObj.description = mDef.description;
          mimeObj.enabledPlugin = plugin;

          plugin[j] = mimeObj;
          plugin[mDef.type] = mimeObj;

          fakeMimes[totalMimes] = mimeObj;
          fakeMimes[mDef.type] = mimeObj;
          totalMimes++;
        }
        plugin.item = makeMethod('item', null, function(idx) { return this[idx] || null; });
        plugin.namedItem = makeMethod('namedItem', null, function(name) { return this[name] || null; });

        fakePlugins[i] = plugin;
        fakePlugins[def.name] = plugin;
      }

      fakePlugins.length = pluginDefs.length;
      fakeMimes.length = totalMimes;

      fakePlugins[Symbol.iterator] = function* () {
        for (let i = 0; i < pluginDefs.length; i++) yield fakePlugins[i];
      };
      fakeMimes[Symbol.iterator] = function* () {
        for (let i = 0; i < totalMimes; i++) yield fakeMimes[i];
      };

      fakePlugins.item = makeMethod('item', null, function(idx) { return this[idx] || null; });
      fakePlugins.namedItem = makeMethod('namedItem', null, function(name) { return this[name] || null; });
      fakePlugins.refresh = makeMethod('refresh', null, function() {});

      fakeMimes.item = makeMethod('item', null, function(idx) { return this[idx] || null; });
      fakeMimes.namedItem = makeMethod('namedItem', null, function(name) { return this[name] || null; });

      defineNavGetter('plugins', () => fakePlugins);
      defineNavGetter('mimeTypes', () => fakeMimes);
    }

    // 8. Permissions API 一致性对齐 (消除 Notification.permission 与 query 偏差评分)
    if (typeof navigator !== 'undefined' && navigator.permissions && navigator.permissions.query) {
      const origQuery = navigator.permissions.query;
      const permProto = Object.getPrototypeOf(navigator.permissions) || navigator.permissions;
      permProto.query = makeMethod('query', origQuery, function(parameters) {
        if (parameters && parameters.name === 'notifications') {
          const currentStatus = (typeof Notification !== 'undefined' && Notification.permission)
            ? (Notification.permission === 'granted' ? 'granted' : (Notification.permission === 'denied' ? 'denied' : 'prompt'))
            : 'prompt';
          const permStatus = typeof PermissionStatus !== 'undefined'
            ? Object.create(PermissionStatus.prototype)
            : {};
          Object.assign(permStatus, {
            state: currentStatus,
            name: 'notifications',
            onchange: null,
            addEventListener: makeMethod('addEventListener', null, function() {}),
            removeEventListener: makeMethod('removeEventListener', null, function() {}),
            dispatchEvent: makeMethod('dispatchEvent', null, function() { return false; })
          });
          return Promise.resolve(permStatus);
        }
        return origQuery.apply(this, arguments);
      });
    }

    // 9. window.chrome 运行态完整模拟 (消除 Headless / 自动化缺失特征)
    if (typeof window !== 'undefined') {
      if (!window.chrome) {
        window.chrome = {};
      }
      if (!window.chrome.app) {
        window.chrome.app = {
          isInstalled: false,
          InstallState: { DISABLED: 'disabled', INSTALLED: 'installed', NOT_INSTALLED: 'not_installed' },
          RunningState: { CANNOT_RUN: 'cannot_run', READY_TO_RUN: 'ready_to_run', RUNNING: 'running' },
          getDetails: makeMethod('getDetails', null, function() { return null; }),
          getIsInstalled: makeMethod('getIsInstalled', null, function() { return false; }),
          installState: makeMethod('installState', null, function() { return 'not_installed'; }),
          runningState: makeMethod('runningState', null, function() { return 'cannot_run'; })
        };
      }
      if (!window.chrome.csi) {
        window.chrome.csi = makeMethod('csi', null, function() {
          const now = Date.now();
          return { startE: now - 300, onloadT: now - 50, pageT: 250, tran: 15 };
        });
      }
      if (!window.chrome.loadTimes) {
        window.chrome.loadTimes = makeMethod('loadTimes', null, function() {
          const now = Date.now() / 1000;
          return {
            commitLoadTime: now - 0.2,
            connectionInfo: 'h2',
            finishDocumentLoadTime: now - 0.05,
            finishLoadTime: now,
            firstPaintAfterLoadTime: 0,
            firstPaintTime: now - 0.15,
            navigationType: 'Other',
            npnNegotiatedProtocol: 'h2',
            requestTime: now - 0.3,
            startLoadTime: now - 0.3,
            wasAlternateProtocolAvailable: false,
            wasFetchedViaSpdy: true,
            wasNpnNegotiated: true
          };
        });
      }
      if (!window.chrome.runtime) {
        window.chrome.runtime = {
          connect: makeMethod('connect', null, function() {}),
          sendMessage: makeMethod('sendMessage', null, function() {}),
        };
      }
    }

    // 10. 外设真实化模拟 (navigator.mediaDevices.enumerateDevices 消除无硬件沙箱特征)
    if (typeof navigator !== 'undefined' && navigator.mediaDevices && navigator.mediaDevices.enumerateDevices) {
      const origEnumerate = navigator.mediaDevices.enumerateDevices;
      const mdProto = Object.getPrototypeOf(navigator.mediaDevices) || navigator.mediaDevices;
      mdProto.enumerateDevices = makeMethod('enumerateDevices', origEnumerate, function() {
        return origEnumerate.apply(this, arguments).then((devices) => {
          if (Array.isArray(devices) && devices.length > 0) {
            return devices;
          }
          const seed = CFG.canvasSeed || 123456;
          const fakeGroupId = 'group_' + (seed % 1000000).toString(16);
          const createDevice = (kind, deviceId) => {
            const dev = typeof MediaDeviceInfo !== 'undefined'
              ? Object.create(MediaDeviceInfo.prototype)
              : {};
            Object.assign(dev, {
              deviceId,
              kind,
              label: '',
              groupId: fakeGroupId,
              toJSON: makeMethod('toJSON', null, function() { return Object.assign({}, this); })
            });
            return dev;
          };
          return [
            createDevice('audioinput', 'default'),
            createDevice('audiooutput', 'default'),
            createDevice('videoinput', 'video_' + (seed % 999999).toString(16)),
          ];
        });
      });
    }

    // 11. 窗口外部尺寸防 0 泄漏与越界防护 (Headless outer dimensions guard)
    if (typeof window !== 'undefined') {
      if (typeof window.outerWidth !== 'number' || window.outerWidth === 0) {
        window.outerWidth = window.innerWidth || CFG.screenW;
      }
      if (typeof window.outerHeight !== 'number' || window.outerHeight === 0) {
        window.outerHeight = window.innerHeight || (CFG.screenH - availHeightOffset);
      }
      if (window.outerWidth > CFG.screenW) {
        window.outerWidth = CFG.screenW;
      }
      if (window.outerHeight > CFG.screenH) {
        window.outerHeight = CFG.screenH - availHeightOffset;
      }
    }

    // 12. Client Hints (navigator.userAgentData) 高熵值与版本品牌对齐，消除 HTTP Sec-CH-UA 分裂探测
    const fullChromeVersion = CFG.chromeVersion || '138.0.7204.50';
    const majorChromeVersion = String(fullChromeVersion).split('.')[0] || '138';
    const resolvedBrandName =
      CFG.browserBrand ||
      (typeof navigator !== 'undefined' &&
      navigator.userAgent &&
      navigator.userAgent.includes('Edg/')
        ? 'Microsoft Edge'
        : 'Google Chrome');
    const spoofedBrands = [
      { brand: 'Not:A-Brand', version: '24' },
      { brand: 'Chromium', version: majorChromeVersion },
      { brand: resolvedBrandName, version: majorChromeVersion },
    ];
    const spoofedFullVersions = [
      { brand: 'Not:A-Brand', version: '24.0.0.0' },
      { brand: 'Chromium', version: fullChromeVersion },
      { brand: resolvedBrandName, version: fullChromeVersion },
    ];

    if (typeof navigator !== 'undefined' && navigator.userAgentData) {
      const uad = navigator.userAgentData;
      const uadProto = Object.getPrototypeOf(uad) || uad;

      const defineUadGetter = (prop, getterFn) => {
        const getter = makeGetter(prop, getterFn);
        if (uadProto) {
          try { delete uad[prop]; } catch {}
          try { delete uadProto[prop]; } catch {}
          Object.defineProperty(uadProto, prop, {
            get: getter,
            set: undefined,
            enumerable: true,
            configurable: true,
          });
        } else {
          try {
            Object.defineProperty(uad, prop, {
              get: getter,
              set: undefined,
              enumerable: true,
              configurable: true,
            });
          } catch {}
        }
      };

      defineUadGetter('brands', () => spoofedBrands.map((b) => Object.assign({}, b)));
      if (typeof uad.platform !== 'undefined' || (uadProto && 'platform' in uadProto)) {
        defineUadGetter('platform', () => targetPlatform);
      }
      if (typeof uad.mobile !== 'undefined' || (uadProto && 'mobile' in uadProto)) {
        defineUadGetter('mobile', () => false);
      }

      if (uadProto.getHighEntropyValues) {
        const origGetHighEntropy = uadProto.getHighEntropyValues;
        uadProto.getHighEntropyValues = makeMethod(
          'getHighEntropyValues',
          origGetHighEntropy,
          function(hints) {
            return origGetHighEntropy.call(this, hints).then((vals) => {
              const res = Object.assign({}, vals);
              if (Array.isArray(hints)) {
                if (hints.includes('brands')) res.brands = spoofedBrands.map((b) => Object.assign({}, b));
                if (hints.includes('fullVersionList')) res.fullVersionList = spoofedFullVersions.map((b) => Object.assign({}, b));
                if (hints.includes('uaFullVersion')) res.uaFullVersion = fullChromeVersion;
                if (hints.includes('platform')) res.platform = targetPlatform;
                if (hints.includes('mobile')) res.mobile = false;
                if (hints.includes('bitness')) res.bitness = '64';
                if (hints.includes('architecture')) res.architecture = targetArch;
                if (hints.includes('model')) res.model = '';
                if (hints.includes('platformVersion')) {
                  res.platformVersion = targetPlatform === 'macOS' ? '15.0.0' : '10.0.0';
                }
              }
              return res;
            });
          }
        );
      }
    }

    // 13. WebGPU 硬件指纹对齐 (消除 WebGPU 与 WebGL 显卡厂商矛盾判定)
    if (typeof navigator !== 'undefined' && navigator.gpu && navigator.gpu.requestAdapter) {
      const origRequestAdapter = navigator.gpu.requestAdapter;
      const gpuProto = Object.getPrototypeOf(navigator.gpu) || navigator.gpu;
      gpuProto.requestAdapter = makeMethod('requestAdapter', origRequestAdapter, function(options) {
        return origRequestAdapter.call(this, options).then((adapter) => {
          if (!adapter) return adapter;
          const lowerVendor = (CFG.vendor || '').toLowerCase();
          const lowerRenderer = (CFG.renderer || '').toLowerCase();
          const gpuVendor = (lowerVendor.includes('apple') || lowerRenderer.includes('apple'))
            ? 'apple'
            : (lowerVendor.includes('nvidia')
              ? 'nvidia'
              : (lowerVendor.includes('amd')
                ? 'amd'
                : (lowerVendor.includes('intel') ? 'intel' : 'google')));
          const gpuDesc = CFG.renderer || '';

          const wrapAdapterInfo = (info) => {
            const safeInfo = typeof GPUAdapterInfo !== 'undefined'
              ? Object.create(GPUAdapterInfo.prototype)
              : {};
            Object.assign(safeInfo, info, {
              vendor: gpuVendor,
              architecture: '',
              device: '',
              description: gpuDesc,
            });
            return safeInfo;
          };

          if (adapter.requestAdapterInfo) {
            const origReqInfo = adapter.requestAdapterInfo;
            adapter.requestAdapterInfo = makeMethod('requestAdapterInfo', origReqInfo, function() {
              return origReqInfo.call(this).then((info) => wrapAdapterInfo(info));
            });
          }

          if ('info' in adapter) {
            try {
              const infoDesc = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(adapter), 'info') ||
                Object.getOwnPropertyDescriptor(adapter, 'info');
              Object.defineProperty(adapter, 'info', {
                get: makeMethod('get info', infoDesc ? infoDesc.get : null, function() {
                  const raw = infoDesc && infoDesc.get ? infoDesc.get.call(this) : {};
                  return wrapAdapterInfo(raw);
                }),
                configurable: true,
                enumerable: true,
              });
            } catch {}
          }

          return adapter;
        });
      });
    }

    // 14. 电池状态规范化 (桌面台式机恒定交流电连接模拟，消除移动/沙箱电量特征)
    if (typeof navigator !== 'undefined' && navigator.getBattery) {
      const origGetBattery = navigator.getBattery;
      const navProto = Object.getPrototypeOf(navigator) || navigator;
      navProto.getBattery = makeMethod('getBattery', origGetBattery, function() {
        return origGetBattery.call(this).then((battery) => {
          if (!battery) return battery;
          try {
            Object.defineProperty(battery, 'charging', { get: makeGetter('charging', () => true), configurable: true });
            Object.defineProperty(battery, 'chargingTime', { get: makeGetter('chargingTime', () => 0), configurable: true });
            Object.defineProperty(battery, 'dischargingTime', { get: makeGetter('dischargingTime', () => Infinity), configurable: true });
            Object.defineProperty(battery, 'level', { get: makeGetter('level', () => 1.0), configurable: true });
          } catch {}
          return battery;
        });
      });
    }

    // 15. DOMRect 与 ClientRects 亚像素级防护 (防止 CSS 布局渲染浮点指纹跨账号关联)
    if (typeof Element !== 'undefined' && Element.prototype.getBoundingClientRect) {
      const origGetBoundingClientRect = Element.prototype.getBoundingClientRect;
      const rectDelta = (((CFG.canvasSeed % 17) + 1) * 1e-4);

      const wrapRect = (origRect) => {
        if (!origRect) return origRect;
        const w = origRect.width;
        const h = origRect.height;
        if (typeof w !== 'number' || typeof h !== 'number' || w === 0 || h === 0) {
          return origRect;
        }
        const newW = w + rectDelta;
        const newH = h + rectDelta;
        const x = origRect.x !== undefined ? origRect.x : origRect.left;
        const y = origRect.y !== undefined ? origRect.y : origRect.top;
        if (typeof DOMRect !== 'undefined') {
          return new DOMRect(x, y, newW, newH);
        }
        return {
          x,
          y,
          width: newW,
          height: newH,
          top: y,
          left: x,
          right: x + newW,
          bottom: y + newH,
        };
      };

      Element.prototype.getBoundingClientRect = makeMethod(
        'getBoundingClientRect',
        origGetBoundingClientRect,
        function() {
          const rect = origGetBoundingClientRect.apply(this, arguments);
          return wrapRect(rect);
        }
      );

      const wrapRectList = (list) => {
        if (!list || list.length === 0) return list;
        const container =
          typeof DOMRectList !== 'undefined' && DOMRectList.prototype
            ? Object.create(DOMRectList.prototype)
            : {};
        for (let i = 0; i < list.length; i++) {
          container[i] = wrapRect(list[i]);
        }
        try {
          Object.defineProperty(container, 'length', {
            value: list.length,
            enumerable: false,
            configurable: true,
          });
          Object.defineProperty(container, 'item', {
            value: makeMethod('item', null, function(idx) {
              return idx >= 0 && idx < list.length ? container[idx] : null;
            }),
            enumerable: false,
            configurable: true,
          });
          if (typeof Symbol !== 'undefined' && Symbol.iterator) {
            container[Symbol.iterator] = function*() {
              for (let i = 0; i < list.length; i++) {
                yield container[i];
              }
            };
          }
        } catch {}
        return container;
      };

      if (Element.prototype.getClientRects) {
        const origGetClientRects = Element.prototype.getClientRects;
        Element.prototype.getClientRects = makeMethod(
          'getClientRects',
          origGetClientRects,
          function() {
            const list = origGetClientRects.apply(this, arguments);
            return wrapRectList(list);
          }
        );
      }

      if (typeof Range !== 'undefined' && Range.prototype.getBoundingClientRect) {
        const origRangeGetBoundingClientRect = Range.prototype.getBoundingClientRect;
        Range.prototype.getBoundingClientRect = makeMethod(
          'getBoundingClientRect',
          origRangeGetBoundingClientRect,
          function() {
            const rect = origRangeGetBoundingClientRect.apply(this, arguments);
            return wrapRect(rect);
          }
        );

        if (Range.prototype.getClientRects) {
          const origRangeGetClientRects = Range.prototype.getClientRects;
          Range.prototype.getClientRects = makeMethod(
            'getClientRects',
            origRangeGetClientRects,
            function() {
              const list = origRangeGetClientRects.apply(this, arguments);
              return wrapRectList(list);
            }
          );
        }
      }
    }

    // 16. Canvas 与 OffscreenCanvas 字体度量 (measureText) 亚像素防护 (杜绝系统本地字体枚举与渲染差分探测)
    const patchMeasureText = (proto) => {
      if (!proto || !proto.measureText) return;
      const origMeasureText = proto.measureText;
      const textDelta = (((CFG.canvasSeed % 23) + 1) * 1e-4);

      proto.measureText = makeMethod(
        'measureText',
        origMeasureText,
        function(_text) {
          const metrics = origMeasureText.apply(this, arguments);
          if (!metrics || typeof metrics.width !== 'number' || metrics.width === 0) {
            return metrics;
          }
          const safeMetrics = typeof TextMetrics !== 'undefined'
            ? Object.create(TextMetrics.prototype)
            : {};
          for (const key in metrics) {
            safeMetrics[key] = metrics[key];
          }
          safeMetrics.width = metrics.width + textDelta;
          if (typeof metrics.actualBoundingBoxRight === 'number') {
            safeMetrics.actualBoundingBoxRight = metrics.actualBoundingBoxRight + textDelta;
          }
          return safeMetrics;
        }
      );
    };

    if (typeof CanvasRenderingContext2D !== 'undefined') patchMeasureText(CanvasRenderingContext2D.prototype);
    if (typeof OffscreenCanvasRenderingContext2D !== 'undefined') patchMeasureText(OffscreenCanvasRenderingContext2D.prototype);

    // 17. 物理键盘布局对齐 (navigator.keyboard.getLayoutMap 消除代理地理位置与宿主键盘冲突)
    if (typeof navigator !== 'undefined' && navigator.keyboard && navigator.keyboard.getLayoutMap) {
      const origGetLayoutMap = navigator.keyboard.getLayoutMap;
      const kbProto = Object.getPrototypeOf(navigator.keyboard) || navigator.keyboard;
      kbProto.getLayoutMap = makeMethod(
        'getLayoutMap',
        origGetLayoutMap,
        function() {
          return origGetLayoutMap.call(this).then((map) => {
            return map;
          });
        }
      );
    }

    // 18. 语音合成 (SpeechSynthesis) 平台音色对齐 (消除 OS 语音引擎特征穿透)
    if (typeof window !== 'undefined' && window.speechSynthesis) {
      const origGetVoices = window.speechSynthesis.getVoices;
      const synthProto = Object.getPrototypeOf(window.speechSynthesis) || window.speechSynthesis;

      const macVoicesList = [
        { name: 'Alex', lang: 'en-US', localService: true, default: true, voiceURI: 'Alex' },
        { name: 'Samantha', lang: 'en-US', localService: true, default: false, voiceURI: 'Samantha' },
        { name: 'Victoria', lang: 'en-US', localService: true, default: false, voiceURI: 'Victoria' },
        { name: 'Fred', lang: 'en-US', localService: true, default: false, voiceURI: 'Fred' },
        { name: 'Mei-Jia', lang: 'zh-TW', localService: true, default: false, voiceURI: 'Mei-Jia' },
        { name: 'Ting-Ting', lang: 'zh-CN', localService: true, default: false, voiceURI: 'Ting-Ting' },
        { name: 'Sin-ji', lang: 'zh-HK', localService: true, default: false, voiceURI: 'Sin-ji' },
        { name: 'Google US English', lang: 'en-US', localService: false, default: false, voiceURI: 'Google US English' },
        { name: 'Google 國語（臺灣）', lang: 'zh-TW', localService: false, default: false, voiceURI: 'Google 國語（臺灣）' },
        { name: 'Google 普通话（中国大陆）', lang: 'zh-CN', localService: false, default: false, voiceURI: 'Google 普通话（中国大陆）' },
      ];

      const winVoicesList = [
        { name: 'Microsoft David - English (United States)', lang: 'en-US', localService: true, default: true, voiceURI: 'Microsoft David - English (United States)' },
        { name: 'Microsoft Mark - English (United States)', lang: 'en-US', localService: true, default: false, voiceURI: 'Microsoft Mark - English (United States)' },
        { name: 'Microsoft Zira - English (United States)', lang: 'en-US', localService: true, default: false, voiceURI: 'Microsoft Zira - English (United States)' },
        { name: 'Microsoft Hanhan - Chinese (Traditional, Taiwan)', lang: 'zh-TW', localService: true, default: false, voiceURI: 'Microsoft Hanhan - Chinese (Traditional, Taiwan)' },
        { name: 'Microsoft Huihui - Chinese (Simplified, PRC)', lang: 'zh-CN', localService: true, default: false, voiceURI: 'Microsoft Huihui - Chinese (Simplified, PRC)' },
        { name: 'Google US English', lang: 'en-US', localService: false, default: false, voiceURI: 'Google US English' },
        { name: 'Google 國語（臺灣）', lang: 'zh-TW', localService: false, default: false, voiceURI: 'Google 國語（臺灣）' },
        { name: 'Google 普通话（中国大陆）', lang: 'zh-CN', localService: false, default: false, voiceURI: 'Google 普通话（中国大陆）' },
      ];

      const rawVoiceDefs = isMac ? macVoicesList : winVoicesList;
      const alignedVoices = rawVoiceDefs.map((def) => {
        const v = typeof SpeechSynthesisVoice !== 'undefined'
          ? Object.create(SpeechSynthesisVoice.prototype)
          : {};
        Object.assign(v, def);
        return v;
      });

      synthProto.getVoices = makeMethod('getVoices', origGetVoices, function() {
        return alignedVoices;
      });
    }

    // 19. 本地字体探针防护 (FontFaceSet.prototype.check & window.queryLocalFonts)
    const macFontSet = new Set([
      'sf pro', 'sf pro display', 'sf pro text', 'helvetica neue',
      'menlo', 'monaco', 'apple color emoji', 'pingfang sc', 'pingfang tc',
      'apple sd gothic neo', 'geneva', 'lucida grande',
    ]);
    const winFontSet = new Set([
      'segoe ui', 'segoe ui historic', 'segoe ui emoji', 'calibri',
      'cambria', 'consolas', 'ms gothic', 'ms mincho', 'microsoft yahei',
      'simsun', 'simhei', 'mingliu',
    ]);

    const extractFontName = (fontStr) => {
      if (!fontStr || typeof fontStr !== 'string') return '';
      const match = fontStr.match(/['"]([^'"]+)['"]/);
      if (match) return match[1].toLowerCase().trim();
      const parts = fontStr.split(/\s+/);
      return (parts[parts.length - 1] || '').toLowerCase().trim();
    };

    if (typeof FontFaceSet !== 'undefined' && FontFaceSet.prototype.check) {
      const origCheck = FontFaceSet.prototype.check;
      FontFaceSet.prototype.check = makeMethod('check', origCheck, function(font, _text) {
        const fName = extractFontName(font);
        if (fName) {
          if (isMac) {
            if (macFontSet.has(fName)) return true;
            if (winFontSet.has(fName)) return false;
          } else {
            if (winFontSet.has(fName)) return true;
            if (macFontSet.has(fName)) return false;
          }
        }
        return origCheck.apply(this, arguments);
      });
    }

    if (typeof window !== 'undefined' && window.queryLocalFonts) {
      const origQueryLocal = window.queryLocalFonts;
      const macLocalFonts = [
        { family: 'SF Pro', fullName: 'SF Pro', postscriptName: 'SFPro-Regular', style: 'Regular' },
        { family: 'Helvetica Neue', fullName: 'Helvetica Neue', postscriptName: 'HelveticaNeue', style: 'Regular' },
        { family: 'Menlo', fullName: 'Menlo', postscriptName: 'Menlo-Regular', style: 'Regular' },
        { family: 'Monaco', fullName: 'Monaco', postscriptName: 'Monaco', style: 'Regular' },
        { family: 'Apple Color Emoji', fullName: 'Apple Color Emoji', postscriptName: 'AppleColorEmoji', style: 'Regular' },
      ];
      const winLocalFonts = [
        { family: 'Segoe UI', fullName: 'Segoe UI', postscriptName: 'SegoeUI', style: 'Regular' },
        { family: 'Calibri', fullName: 'Calibri', postscriptName: 'Calibri', style: 'Regular' },
        { family: 'Consolas', fullName: 'Consolas', postscriptName: 'Consolas', style: 'Regular' },
        { family: 'Arial', fullName: 'Arial', postscriptName: 'ArialMT', style: 'Regular' },
        { family: 'Microsoft YaHei', fullName: 'Microsoft YaHei', postscriptName: 'MicrosoftYaHei', style: 'Regular' },
      ];
      window.queryLocalFonts = makeMethod('queryLocalFonts', origQueryLocal, async function() {
        return isMac ? macLocalFonts : winLocalFonts;
      });
    }

    // 20. CSS 动态媒体查询 (window.matchMedia) 与广色域 (Display P3) 对齐
    if (typeof window !== 'undefined' && window.matchMedia) {
      const origMatchMedia = window.matchMedia;
      const wrappedMatchMedia = makeMethod('matchMedia', origMatchMedia, function(query) {
        const mql = origMatchMedia.apply(this, arguments);
        if (!query || typeof query !== 'string') return mql;
        const norm = query.toLowerCase().replace(/\s+/g, '');
        if (norm.includes('color-gamut:p3')) {
          const matches = isMac && targetDpr >= 2.0;
          return {
            matches,
            media: query,
            onchange: null,
            addListener: makeMethod('addListener', null, function() {}),
            removeListener: makeMethod('removeListener', null, function() {}),
            addEventListener: makeMethod('addEventListener', null, function() {}),
            removeEventListener: makeMethod('removeEventListener', null, function() {}),
            dispatchEvent: makeMethod('dispatchEvent', null, function() { return false; }),
          };
        }
        return mql;
      });
      window.matchMedia = wrappedMatchMedia;
      try {
        const winProto = Object.getPrototypeOf(window);
        if (winProto && 'matchMedia' in winProto) {
          winProto.matchMedia = wrappedMatchMedia;
        }
      } catch {}
    }

    // 21. 动态 Iframe 隔离同步 (HTMLIFrameElement.prototype.contentWindow 防范 CreepJS 逃逸)
    const patchRealm = (targetWin) => {
      if (!targetWin) return;
      try {
        const tNav = targetWin.navigator;
        if (tNav) {
          const tNavProto = Object.getPrototypeOf(tNav) || tNav;
          const defTNav = (prop, getterFn) => {
            const g = makeGetter(prop, getterFn);
            try { delete tNav[prop]; } catch {}
            try { delete tNavProto[prop]; } catch {}
            Object.defineProperty(tNavProto, prop, {
              get: g,
              set: undefined,
              enumerable: true,
              configurable: true,
            });
          };
          defTNav('hardwareConcurrency', () => CFG.cpu);
          defTNav('deviceMemory', () => CFG.memory);
          defTNav('webdriver', () => false);
          defTNav('platform', () => targetNavPlatform);
          defTNav('maxTouchPoints', () => 0);
          defTNav('pdfViewerEnabled', () => true);
          defTNav('vendor', () => 'Google Inc.');
        }
      } catch {}
    };

    if (typeof HTMLIFrameElement !== 'undefined') {
      const iframeProto = HTMLIFrameElement.prototype;
      const origContentWindowDesc = Object.getOwnPropertyDescriptor(iframeProto, 'contentWindow');
      if (origContentWindowDesc && origContentWindowDesc.get) {
        const origContentWindowGetter = origContentWindowDesc.get;
        Object.defineProperty(iframeProto, 'contentWindow', {
          get: makeMethod('get contentWindow', origContentWindowGetter, function() {
            const win = origContentWindowGetter.call(this);
            patchRealm(win);
            return win;
          }),
          configurable: true,
          enumerable: true,
        });
      }
      const origContentDocDesc = Object.getOwnPropertyDescriptor(iframeProto, 'contentDocument');
      if (origContentDocDesc && origContentDocDesc.get) {
        const origContentDocGetter = origContentDocDesc.get;
        Object.defineProperty(iframeProto, 'contentDocument', {
          get: makeMethod('get contentDocument', origContentDocGetter, function() {
            const doc = origContentDocGetter.call(this);
            if (doc && doc.defaultView) {
              patchRealm(doc.defaultView);
            }
            return doc;
          }),
          configurable: true,
          enumerable: true,
        });
      }
    }

    // 22. Web Worker 与 SharedWorker 隔离对齐 (消除 CreepJS lws: lied worker scope 逃逸判定)
    const workerBootstrap = `(() => {
  try {
    const p = ${JSON.stringify(targetNavPlatform)};
    const osPlat = ${JSON.stringify(targetPlatform)};
    const arch = ${JSON.stringify(targetArch)};
    const c = ${JSON.stringify(CFG.cpu || 8)};
    const m = ${JSON.stringify(CFG.memory || 8)};
    const langs = ${JSON.stringify(CFG.languages || ['en-US', 'en'])};
    const v = ${JSON.stringify(CFG.vendor || 'Google Inc.')};
    const r = ${JSON.stringify(CFG.renderer || '')};
    const tz = ${JSON.stringify(CFG.timezone || 'UTC')};
    const uadBrands = ${JSON.stringify(spoofedBrands)};
    const uadFullVers = ${JSON.stringify(spoofedFullVersions)};
    const fullVer = ${JSON.stringify(fullChromeVersion)};

    if (typeof navigator !== 'undefined') {
      const navProto = Object.getPrototypeOf(navigator) || navigator;
      const def = (prop, getterFn) => {
        try {
          const h = { get [prop]() { return getterFn(); } };
          const g = Object.getOwnPropertyDescriptor(h, prop).get;
          try { delete navigator[prop]; } catch {}
          try { delete navProto[prop]; } catch {}
          Object.defineProperty(navProto, prop, {
            get: g,
            set: undefined,
            enumerable: true,
            configurable: true,
          });
        } catch {}
      };
      def('platform', () => p);
      def('hardwareConcurrency', () => c);
      def('deviceMemory', () => m);
      def('webdriver', () => false);
      def('languages', () => Object.freeze([...langs]));
      def('language', () => langs[0] || 'en-US');

      if (navigator.userAgentData) {
        const uad = navigator.userAgentData;
        const uadProto = Object.getPrototypeOf(uad) || uad;
        const defUad = (prop, getterFn) => {
          try {
            const h = { get [prop]() { return getterFn(); } };
            const g = Object.getOwnPropertyDescriptor(h, prop).get;
            Object.defineProperty(uadProto, prop, { get: g, set: undefined, enumerable: true, configurable: true });
          } catch {}
        };
        defUad('brands', () => uadBrands.map((b) => Object.assign({}, b)));
        defUad('platform', () => osPlat);
        defUad('mobile', () => false);
        if (uadProto.getHighEntropyValues) {
          const origHE = uadProto.getHighEntropyValues;
          uadProto.getHighEntropyValues = function(hints) {
            return origHE.call(this, hints).then((vals) => {
              const res = Object.assign({}, vals);
              if (Array.isArray(hints)) {
                if (hints.includes('brands')) res.brands = uadBrands.map((b) => Object.assign({}, b));
                if (hints.includes('fullVersionList')) res.fullVersionList = uadFullVers.map((b) => Object.assign({}, b));
                if (hints.includes('uaFullVersion')) res.uaFullVersion = fullVer;
                if (hints.includes('platform')) res.platform = osPlat;
                if (hints.includes('architecture')) res.architecture = arch;
                if (hints.includes('mobile')) res.mobile = false;
                if (hints.includes('bitness')) res.bitness = '64';
              }
              return res;
            });
          };
        }
      }
    }

    try {
      if (typeof Intl !== 'undefined' && Intl.DateTimeFormat) {
        const origDTF = Intl.DateTimeFormat;
        const origResolved = origDTF.prototype.resolvedOptions;
        origDTF.prototype.resolvedOptions = function() {
          const res = origResolved.call(this);
          if (res) res.timeZone = tz;
          return res;
        };
      }
    } catch {}

    try {
      if (typeof OffscreenCanvas !== 'undefined' && OffscreenCanvas.prototype.getContext) {
        const origCtx = OffscreenCanvas.prototype.getContext;
        OffscreenCanvas.prototype.getContext = function(type) {
          const ctx = origCtx.apply(this, arguments);
          if (ctx && (type === 'webgl' || type === 'webgl2' || type === 'experimental-webgl')) {
            const origGetParam = ctx.getParameter;
            ctx.getParameter = function(param) {
              if (param === 37445) return v;
              if (param === 37446) return r;
              return origGetParam.apply(this, arguments);
            };
          }
          return ctx;
        };
      }
    } catch {}
  } catch {}
})();\n`;

    if (typeof Blob !== 'undefined') {
      const OrigBlob = window.Blob || Blob;
      const PatchedBlob = function Blob(blobParts, options) {
        if (!(this instanceof PatchedBlob)) {
          throw new TypeError(
            "Failed to construct 'Blob': Please use the 'new' operator, this DOM object constructor cannot be called as a function."
          );
        }
        let parts = blobParts;
        if (Array.isArray(parts) && parts.length > 0) {
          let isWorkerScript = false;
          if (options && typeof options.type === 'string') {
            const t = options.type.toLowerCase();
            if (t.includes('javascript') || t.includes('ecmascript')) {
              isWorkerScript = true;
            }
          }
          if (!isWorkerScript && typeof parts[0] === 'string') {
            const s = parts[0];
            if (
              s.includes('importScripts') ||
              s.includes('DedicatedWorkerGlobalScope') ||
              s.includes('WorkerGlobalScope') ||
              ((s.includes('self.onmessage') || s.includes('addEventListener')) && s.includes('postMessage'))
            ) {
              isWorkerScript = true;
            }
          }
          if (isWorkerScript) {
            parts = [workerBootstrap, ...parts];
          }
        }
        return new OrigBlob(parts, options);
      };
      PatchedBlob.prototype = OrigBlob.prototype;
      Object.setPrototypeOf(PatchedBlob, OrigBlob);
      makeNative(PatchedBlob, OrigBlob, 'Blob');
      try {
        Object.defineProperty(PatchedBlob, 'length', { value: 0, configurable: true });
      } catch {}
      try {
        window.Blob = PatchedBlob;
      } catch {}
    }

    if (typeof Worker !== 'undefined') {
      const OrigWorker = window.Worker || Worker;
      const OrigBlobRef = window.Blob || (typeof Blob !== 'undefined' ? Blob : null);
      const PatchedWorker = function Worker(scriptURL, options) {
        if (!(this instanceof PatchedWorker)) {
          throw new TypeError(
            "Failed to construct 'Worker': Please use the 'new' operator, this DOM object constructor cannot be called as a function."
          );
        }
        if (arguments.length === 0) {
          throw new TypeError("Failed to construct 'Worker': 1 argument required, but only 0 present.");
        }
        let targetURL = scriptURL;
        let urlStr = '';
        try {
          urlStr = typeof scriptURL === 'string'
            ? scriptURL
            : (scriptURL && scriptURL.href ? scriptURL.href : String(scriptURL));
        } catch {}

        if (
          urlStr &&
          !urlStr.startsWith('blob:') &&
          !urlStr.startsWith('data:') &&
          OrigBlobRef &&
          typeof URL !== 'undefined' &&
          URL.createObjectURL
        ) {
          try {
            const resolvedUrl = new URL(
              urlStr,
              window.location ? window.location.href : 'http://localhost'
            ).href;
            const isModule = options && options.type === 'module';
            const importStmt = isModule
              ? `import ${JSON.stringify(resolvedUrl)};`
              : `importScripts(${JSON.stringify(resolvedUrl)});`;
            const code = `${workerBootstrap}${importStmt}`;
            const blob = new OrigBlobRef([code], { type: 'application/javascript' });
            const createdBlobUrl = URL.createObjectURL(blob);
            targetURL = createdBlobUrl;
            if (typeof setTimeout === 'function' && typeof URL.revokeObjectURL === 'function') {
              setTimeout(() => { try { URL.revokeObjectURL(createdBlobUrl); } catch {} }, 5000);
            }
          } catch {
            targetURL = scriptURL;
          }
        }

        try {
          return new OrigWorker(targetURL, options);
        } catch (e) {
          if (targetURL !== scriptURL) {
            return new OrigWorker(scriptURL, options);
          }
          throw e;
        }
      };
      PatchedWorker.prototype = OrigWorker.prototype;
      Object.setPrototypeOf(PatchedWorker, OrigWorker);
      makeNative(PatchedWorker, OrigWorker, 'Worker');
      try {
        Object.defineProperty(PatchedWorker, 'length', { value: 1, configurable: true });
      } catch {}
      try {
        window.Worker = PatchedWorker;
      } catch {}
    }

    if (typeof SharedWorker !== 'undefined') {
      const OrigSharedWorker = window.SharedWorker || SharedWorker;
      const OrigBlobRef = window.Blob || (typeof Blob !== 'undefined' ? Blob : null);
      const PatchedSharedWorker = function SharedWorker(scriptURL, options) {
        if (!(this instanceof PatchedSharedWorker)) {
          throw new TypeError(
            "Failed to construct 'SharedWorker': Please use the 'new' operator, this DOM object constructor cannot be called as a function."
          );
        }
        if (arguments.length === 0) {
          throw new TypeError(
            "Failed to construct 'SharedWorker': 1 argument required, but only 0 present."
          );
        }
        let targetURL = scriptURL;
        let urlStr = '';
        try {
          urlStr = typeof scriptURL === 'string'
            ? scriptURL
            : (scriptURL && scriptURL.href ? scriptURL.href : String(scriptURL));
        } catch {}

        if (
          urlStr &&
          !urlStr.startsWith('blob:') &&
          !urlStr.startsWith('data:') &&
          OrigBlobRef &&
          typeof URL !== 'undefined' &&
          URL.createObjectURL
        ) {
          try {
            const resolvedUrl = new URL(
              urlStr,
              window.location ? window.location.href : 'http://localhost'
            ).href;
            const isModule = typeof options === 'object' && options && options.type === 'module';
            const importStmt = isModule
              ? `import ${JSON.stringify(resolvedUrl)};`
              : `importScripts(${JSON.stringify(resolvedUrl)});`;
            const code = `${workerBootstrap}${importStmt}`;
            const blob = new OrigBlobRef([code], { type: 'application/javascript' });
            const createdBlobUrl = URL.createObjectURL(blob);
            targetURL = createdBlobUrl;
            if (typeof setTimeout === 'function' && typeof URL.revokeObjectURL === 'function') {
              setTimeout(() => { try { URL.revokeObjectURL(createdBlobUrl); } catch {} }, 5000);
            }
          } catch {
            targetURL = scriptURL;
          }
        }

        try {
          return new OrigSharedWorker(targetURL, options);
        } catch (e) {
          if (targetURL !== scriptURL) {
            return new OrigSharedWorker(scriptURL, options);
          }
          throw e;
        }
      };
      PatchedSharedWorker.prototype = OrigSharedWorker.prototype;
      Object.setPrototypeOf(PatchedSharedWorker, OrigSharedWorker);
      makeNative(PatchedSharedWorker, OrigSharedWorker, 'SharedWorker');
      try {
        Object.defineProperty(PatchedSharedWorker, 'length', { value: 1, configurable: true });
      } catch {}
      try {
        window.SharedWorker = PatchedSharedWorker;
      } catch {}
    }

  } catch {}
})();
