// Vortex Web, modo ligero: YouTube en H.264 (como la extensión h264ify). Se le dice a YouTube que no hay
// VP8, VP9 ni AV1, y manda H.264: el formato que casi cualquier tarjeta de video decodifica sola, así el
// procesador descansa. Corre antes que la página y solo en YouTube.
(() => {
  const otro = /vp0?[89]|av0?1/i;
  const tapar = (obj, nombre) => {
    if (!obj || typeof obj[nombre] !== 'function') return;
    const original = obj[nombre].bind(obj);
    obj[nombre] = (tipo) => (otro.test(String(tipo)) ? false : original(tipo));
  };
  tapar(window.MediaSource, 'isTypeSupported');
  tapar(window.ManagedMediaSource, 'isTypeSupported');
  tapar(window.WebKitMediaSource, 'isTypeSupported');
  const puede = HTMLMediaElement.prototype.canPlayType;
  HTMLMediaElement.prototype.canPlayType = function (tipo) {
    return otro.test(String(tipo)) ? '' : puede.call(this, tipo);
  };
  const mc = navigator.mediaCapabilities;
  if (mc && typeof mc.decodingInfo === 'function') {
    const info = mc.decodingInfo.bind(mc);
    mc.decodingInfo = (c) => {
      const tipo = (c && c.video && c.video.contentType) || '';
      return otro.test(tipo)
        ? Promise.resolve({ supported: false, smooth: false, powerEfficient: false })
        : info(c);
    };
  }
})();
