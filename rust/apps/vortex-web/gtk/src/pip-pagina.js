// Vortex Web: la API de imagen en imagen para las páginas (corre en el mundo de la página).
// WebKitGTK no la trae; con esto, el botón de PiP de cada sitio funciona. El trabajo de verdad lo hace
// el script aislado (pip.js), que escucha «vortex-pip-pedir» y «vortex-pip-salir».
(() => {
  const P = HTMLVideoElement.prototype;
  if ('requestPictureInPicture' in P) return;
  const ATR = 'data-vortex-pip';
  const def = (o, n, d) => Object.defineProperty(o, n, Object.assign({ configurable: true }, d));
  def(P, 'requestPictureInPicture', {
    writable: true,
    value: function () {
      if (this.hasAttribute('disablepictureinpicture')) {
        return Promise.reject(new DOMException('Imagen en imagen desactivada', 'InvalidStateError'));
      }
      this.dispatchEvent(new CustomEvent('vortex-pip-pedir', { bubbles: true, composed: true }));
      return Promise.resolve({
        width: 480, height: 270, onresize: null,
        addEventListener() {}, removeEventListener() {}, dispatchEvent() { return true; },
      });
    },
  });
  def(P, 'disablePictureInPicture', {
    get() { return this.hasAttribute('disablepictureinpicture'); },
    set(v) { v ? this.setAttribute('disablepictureinpicture', '') : this.removeAttribute('disablepictureinpicture'); },
  });
  const D = Document.prototype;
  def(D, 'pictureInPictureEnabled', { get() { return true; } });
  def(D, 'pictureInPictureElement', { get() { return this.querySelector('video[' + ATR + ']'); } });
  def(D, 'exitPictureInPicture', {
    writable: true,
    value: function () {
      this.dispatchEvent(new CustomEvent('vortex-pip-salir'));
      return Promise.resolve();
    },
  });
})();
