// Vortex Web: imagen en imagen para cualquier video. Corre en un mundo aislado («vortex»): la página no
// lo ve ni lo puede tocar. Marca el video elegido con data-vortex-pip (y sus ancestros con
// data-vortex-pip-camino); la hoja de estilo del navegador lo pone a llenar la ventana, y la app mueve la
// página a la ventanita flotante. En un iframe, el iframe se marca en su padre, hasta llegar arriba.
(() => {
  if (window.vortexPip) return;
  const ATR = 'data-vortex-pip';
  const CAM = 'data-vortex-pip-camino';
  const CLASE = 'vortex-pip-on';
  const arriba = window === window.top;
  const enviar = (m) => {
    try { window.webkit.messageHandlers.vortexPip.postMessage(m); } catch (_) {}
  };
  const area = (v) => { const r = v.getBoundingClientRect(); return r.width * r.height; };
  const grande = (v) => { const r = v.getBoundingClientRect(); return r.width >= 160 && r.height >= 90; };
  const enPantalla = (v) => {
    const r = v.getBoundingClientRect();
    return grande(v) && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth;
  };
  const videos = () => Array.from(document.querySelectorAll('video'));
  const marcos = () => Array.from(document.querySelectorAll('iframe, frame'));
  const aMarcos = (m) => {
    for (const f of marcos()) { try { f.contentWindow.postMessage(m, '*'); } catch (_) {} }
  };

  // El video que se quiere ver: el que suena (el más grande), o el más grande en pantalla.
  function mejor() {
    const vs = videos().filter((v) => v.readyState > 0 || v.currentSrc);
    const orden = (a, b) => area(b) - area(a);
    return vs.filter((v) => !v.paused && !v.ended && grande(v)).sort(orden)[0]
      || vs.filter(enPantalla).sort(orden)[0] || null;
  }

  // Los sitios tapan el video con capas: vale el video cuya caja tiene el punto.
  function videoEn(x, y) {
    for (const el of document.elementsFromPoint(x, y)) {
      if (el instanceof HTMLVideoElement) return el;
    }
    return videos().find((v) => {
      const r = v.getBoundingClientRect();
      return grande(v) && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
    }) || null;
  }

  let marcado = null;
  const alPausar = () => enviar('pausa');
  const alSeguir = () => enviar('sigue');

  function limpiar() {
    for (const e of document.querySelectorAll('[' + ATR + '], [' + CAM + ']')) {
      e.removeAttribute(ATR);
      e.removeAttribute(CAM);
    }
    document.documentElement.classList.remove(CLASE);
    if (marcado) {
      marcado.removeEventListener('pause', alPausar);
      marcado.removeEventListener('play', alSeguir);
      if (marcado instanceof HTMLVideoElement) marcado.dispatchEvent(new Event('leavepictureinpicture'));
      marcado = null;
    }
  }

  function marcar(el) {
    limpiar();
    marcado = el;
    el.setAttribute(ATR, '');
    for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
      a.setAttribute(CAM, '');
    }
    document.documentElement.classList.add(CLASE);
    ocultarBoton();
    if (el instanceof HTMLVideoElement) {
      el.addEventListener('pause', alPausar);
      el.addEventListener('play', alSeguir);
      enviar(el.paused ? 'pausa' : 'sigue');
      el.dispatchEvent(new Event('enterpictureinpicture'));
    }
    if (arriba) enviar('abrir');
    else window.parent.postMessage({ __vortexPip: 'subir' }, '*');
  }

  function salir(pausar) {
    if (pausar) {
      const v = document.querySelector('video[' + ATR + ']');
      if (v) v.pause();
    }
    limpiar();
    aMarcos({ __vortexPip: 'bajar', pausar: !!pausar });
  }

  // Lo que pide la app. «menu»: el video donde se dio clic derecho.
  let menuVideo = null;
  let menuCuando = 0;
  function elegir(menu) {
    const reciente = menuVideo && Date.now() - menuCuando < 15000;
    const v = menu ? (reciente ? menuVideo : null) : mejor();
    if (v) { marcar(v); return 'si'; }
    aMarcos({ __vortexPip: 'elegir', menu: !!menu });
    return 'marcos';
  }

  function alternar() {
    const v = document.querySelector('video[' + ATR + ']');
    if (v) { v.paused ? v.play() : v.pause(); return; }
    aMarcos({ __vortexPip: 'alternar' });
  }

  window.vortexPip = { elegir, salir, alternar };

  addEventListener('message', (e) => {
    const d = e.data;
    if (!d || typeof d !== 'object' || typeof d.__vortexPip !== 'string') return;
    if (d.__vortexPip === 'subir') {
      const f = marcos().find((x) => x.contentWindow === e.source);
      if (f) marcar(f);
    } else if (e.source === window.parent && !arriba) {
      if (d.__vortexPip === 'bajar') salir(d.pausar);
      else if (d.__vortexPip === 'alternar') alternar();
      else if (d.__vortexPip === 'elegir') {
        const reciente = menuVideo && Date.now() - menuCuando < 15000;
        const v = d.menu ? (reciente ? menuVideo : null) : mejor();
        if (v) marcar(v); else aMarcos(d);
      }
    }
  });

  // El botón de PiP de los sitios (con pip-pagina.js).
  document.addEventListener('vortex-pip-pedir', (e) => {
    if (e.target instanceof HTMLVideoElement) marcar(e.target);
  }, true);
  document.addEventListener('vortex-pip-salir', () => enviar('salir'), true);

  // Clic derecho: recuerda el video para «Imagen en imagen» del menú.
  addEventListener('contextmenu', (e) => {
    menuVideo = videoEn(e.clientX, e.clientY);
    menuCuando = Date.now();
  }, true);

  // Avisa una vez que la página tiene video (para el botón de la barra).
  let avisado = false;
  const hayVideo = (e) => {
    if (avisado || !(e.target instanceof HTMLVideoElement)) return;
    avisado = true;
    enviar('video');
  };
  document.addEventListener('play', hayVideo, true);
  document.addEventListener('loadedmetadata', hayVideo, true);

  // El botón que sale al pasar el mouse por un video.
  let host = null;
  let objetivo = null;
  let esperando = false;
  let temporizador = 0;
  function crearBoton() {
    host = document.createElement('vortex-pip-boton');
    const s = host.style;
    s.cssText = 'all: initial';
    s.position = 'fixed';
    s.zIndex = '2147483647';
    s.top = '0';
    s.left = '0';
    s.display = 'none';
    const raiz = host.attachShadow({ mode: 'closed' });
    const b = document.createElement('button');
    const bs = b.style;
    bs.cssText = 'all: initial';
    bs.display = 'flex';
    bs.alignItems = 'center';
    bs.gap = '7px';
    bs.padding = '7px 12px';
    bs.borderRadius = '10px';
    bs.background = 'rgba(12, 12, 12, 0.88)';
    bs.color = '#f2f2f2';
    bs.font = '600 12.5px "Inter", system-ui, sans-serif';
    bs.cursor = 'pointer';
    bs.boxShadow = '0 4px 14px rgba(0, 0, 0, 0.45)';
    bs.border = '1px solid rgba(255, 255, 255, 0.14)';
    bs.transition = 'background 120ms ease, transform 120ms ease';
    b.title = 'Ver en una ventanita encima de todo (Alt+P)';
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('width', '16');
    svg.setAttribute('height', '16');
    const marco = document.createElementNS(ns, 'rect');
    for (const [k, v] of [['x', '2.5'], ['y', '4.5'], ['width', '19'], ['height', '15'], ['rx', '2.5'],
      ['fill', 'none'], ['stroke', 'currentColor'], ['stroke-width', '2']]) marco.setAttribute(k, v);
    const mini = document.createElementNS(ns, 'rect');
    for (const [k, v] of [['x', '11.5'], ['y', '11'], ['width', '7.5'], ['height', '6'], ['rx', '1.2'],
      ['fill', 'currentColor']]) mini.setAttribute(k, v);
    svg.append(marco, mini);
    const t = document.createElement('span');
    t.textContent = 'Imagen en imagen';
    b.append(svg, t);
    b.addEventListener('mouseenter', () => { bs.background = '#000'; bs.transform = 'scale(1.04)'; });
    b.addEventListener('mouseleave', () => { bs.background = 'rgba(12, 12, 12, 0.88)'; bs.transform = 'none'; });
    for (const ev of ['pointerdown', 'mousedown', 'mouseup', 'dblclick']) {
      b.addEventListener(ev, (e) => e.stopPropagation());
    }
    b.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (objetivo) marcar(objetivo);
    });
    raiz.append(b);
  }
  function ocultarBoton() {
    if (host) host.style.display = 'none';
    objetivo = null;
  }
  function ponerBoton(v) {
    if (!host) crearBoton();
    if (!host.isConnected) document.documentElement.appendChild(host);
    objetivo = v;
    const r = v.getBoundingClientRect();
    host.style.display = 'block';
    const ancho = host.offsetWidth || 150;
    const x = Math.max(r.left + 8, Math.min(r.right, innerWidth) - ancho - 12);
    const y = Math.max(r.top, 0) + 12;
    host.style.transform = 'translate(' + Math.round(x) + 'px, ' + Math.round(y) + 'px)';
  }
  addEventListener('mousemove', (e) => {
    if (esperando) return;
    esperando = true;
    const x = e.clientX;
    const y = e.clientY;
    requestAnimationFrame(() => {
      esperando = false;
      if (document.documentElement.classList.contains(CLASE) || document.fullscreenElement) {
        ocultarBoton();
        return;
      }
      const v = videoEn(x, y);
      clearTimeout(temporizador);
      if (v && grande(v) && !v.hasAttribute('disablepictureinpicture')) {
        ponerBoton(v);
        // Si el mouse se queda quieto, el botón se va como los controles del video.
        temporizador = setTimeout(ocultarBoton, 2500);
      } else {
        ocultarBoton();
      }
    });
  }, { passive: true, capture: true });
  addEventListener('scroll', ocultarBoton, { passive: true, capture: true });
})();
