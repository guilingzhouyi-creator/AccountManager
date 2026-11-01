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
    // 1. 硬件指纹防护
    Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => CFG.cpu, configurable: true });
    Object.defineProperty(navigator, 'deviceMemory', { get: () => CFG.memory, configurable: true });
    Object.defineProperty(navigator, 'webdriver', { get: () => false, configurable: true });

    if (window.screen) {
      Object.defineProperty(window.screen, 'width', { get: () => CFG.screenW, configurable: true });
      Object.defineProperty(window.screen, 'height', { get: () => CFG.screenH, configurable: true });
      Object.defineProperty(window.screen, 'availWidth', { get: () => CFG.screenW, configurable: true });
      Object.defineProperty(window.screen, 'availHeight', { get: () => CFG.screenH - 40, configurable: true });
    }

    // 2. WebGL 指纹模拟
    const patchWebGL = (proto) => {
      if (!proto || !proto.getParameter) return;
      const origGetParameter = proto.getParameter;
      proto.getParameter = function(param) {
        if (param === 37445) return CFG.vendor;
        if (param === 37446) return CFG.renderer;
        return origGetParameter.apply(this, arguments);
      };
    };
    if (window.WebGLRenderingContext) patchWebGL(WebGLRenderingContext.prototype);
    if (window.WebGL2RenderingContext) patchWebGL(WebGL2RenderingContext.prototype);

    // 3. Canvas 噪点防护
    const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
    CanvasRenderingContext2D.prototype.getImageData = function(x, y, w, h) {
      const imgData = origGetImageData.apply(this, arguments);
      if (imgData && imgData.data && imgData.data.length >= 16) {
        const delta = (CFG.canvasSeed % 3) + 1;
        const idx = (CFG.canvasSeed % 12);
        imgData.data[idx] = (imgData.data[idx] + delta) & 255;
      }
      return imgData;
    };

    const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function() {
      try {
        const ctx = this.getContext('2d');
        if (ctx && this.width > 0 && this.height > 0) {
          const px = origGetImageData.call(ctx, 0, 0, 1, 1);
          px.data[0] = (px.data[0] ^ (CFG.canvasSeed & 3)) & 255;
          ctx.putImageData(px, 0, 0);
        }
      } catch (_) {}
      return origToDataURL.apply(this, arguments);
    };

    // 4. AudioContext 噪点防护
    if (window.AudioBuffer && AudioBuffer.prototype.getChannelData) {
      const origGetChannelData = AudioBuffer.prototype.getChannelData;
      AudioBuffer.prototype.getChannelData = function() {
        const data = origGetChannelData.apply(this, arguments);
        if (data && data.length > 10) {
          const offset = ((CFG.audioSeed % 97) + 1) * 1e-7;
          data[0] = data[0] + offset;
        }
        return data;
      };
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
        pc.addEventListener = function(type, listener, options) {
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
        };

        // 劫持 onicecandidate 属性设置器
        let _onicecandidate = null;
        Object.defineProperty(pc, 'onicecandidate', {
          get: () => _onicecandidate,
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
        pc.createOffer = function(options) {
          return origCreateOffer(options).then(offer => {
            if (offer && offer.sdp) {
              offer.sdp = cleanSdp(offer.sdp);
            }
            return offer;
          });
        };

        if (pc.createAnswer) {
          const origCreateAnswer = pc.createAnswer.bind(pc);
          pc.createAnswer = function(options) {
            return origCreateAnswer(options).then(answer => {
              if (answer && answer.sdp) {
                answer.sdp = cleanSdp(answer.sdp);
              }
              return answer;
            });
          };
        }

        return pc;
      };

      WrappedPeerConnection.prototype = OrigPeerConnection.prototype;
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
    const OrigDateTimeFormat = Intl.DateTimeFormat;
    Intl.DateTimeFormat = function(locales, options) {
      const opts = Object.assign({}, options);
      if (!opts.timeZone) {
        opts.timeZone = targetTz;
      }
      return new OrigDateTimeFormat(locales || targetLocale, opts);
    };
    Intl.DateTimeFormat.prototype = OrigDateTimeFormat.prototype;
    Intl.DateTimeFormat.supportedLocalesOf = OrigDateTimeFormat.supportedLocalesOf;

    const origResolved = OrigDateTimeFormat.prototype.resolvedOptions;
    OrigDateTimeFormat.prototype.resolvedOptions = function() {
      const res = origResolved.call(this);
      res.timeZone = targetTz;
      if (!res.locale || res.locale.startsWith('zh-CN')) {
        res.locale = targetLocale;
      }
      return res;
    };

    // 对齐 navigator.language 与 navigator.languages
    Object.defineProperty(navigator, 'language', {
      get: () => targetLocale,
      configurable: true
    });
    Object.defineProperty(navigator, 'languages', {
      get: () => Object.freeze(targetLanguages),
      configurable: true
    });

  } catch (_) {}
})();
