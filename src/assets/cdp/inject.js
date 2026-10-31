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
  };

  try {
    Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => CFG.cpu, configurable: true });
    Object.defineProperty(navigator, 'deviceMemory', { get: () => CFG.memory, configurable: true });
    Object.defineProperty(navigator, 'webdriver', { get: () => false, configurable: true });

    if (window.screen) {
      Object.defineProperty(window.screen, 'width', { get: () => CFG.screenW, configurable: true });
      Object.defineProperty(window.screen, 'height', { get: () => CFG.screenH, configurable: true });
      Object.defineProperty(window.screen, 'availWidth', { get: () => CFG.screenW, configurable: true });
      Object.defineProperty(window.screen, 'availHeight', { get: () => CFG.screenH - 40, configurable: true });
    }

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
  } catch (_) {}
})();
