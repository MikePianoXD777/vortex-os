// Vortex Web: contraseñas. Corre en el mundo aislado «vortex» y solo en el marco principal: la página no
// lo ve. Pide las contraseñas del sitio cuando aparece un campo de contraseña, las llena, deja elegir
// cuenta si hay varias, y al enviar el formulario avisa a la app (que pregunta si se guarda). El sitio
// lo pone la app con la dirección de la pestaña, nunca este script.
(() => {
  if (window.vortexClaves) return;
  const enviar = (m) => {
    try { window.webkit.messageHandlers.vortexClaves.postMessage(m); } catch (_) {}
  };
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    const c = getComputedStyle(el);
    return c.visibility !== 'hidden' && c.display !== 'none' && c.opacity !== '0';
  };
  const TIPOS_USUARIO = ['text', 'email', 'tel', ''];
  const esUsuario = (el) => el instanceof HTMLInputElement && TIPOS_USUARIO.includes(el.type)
    && !el.readOnly && !el.disabled;
  const pareceUsuario = (el) => esUsuario(el) && (/username|email/.test(el.autocomplete || '')
    || el.type === 'email' || /user|mail|login|ident|correo|usuario|cuenta|account/i.test(el.name + ' ' + el.id));
  const contrasenas = () => Array.from(document.querySelectorAll('input[type=password]')).filter(visible);

  // El campo de usuario de una contraseña: el de autocomplete=username, o el texto visible justo antes.
  function usuarioDe(pw) {
    const raiz = pw.form || document;
    const campos = Array.from(raiz.querySelectorAll('input')).filter(visible);
    const auto = campos.find((c) => esUsuario(c) && /username|email/.test(c.autocomplete || ''));
    if (auto) return auto;
    const i = campos.indexOf(pw);
    for (let j = i - 1; j >= 0; j--) if (esUsuario(campos[j])) return campos[j];
    return null;
  }
  // Solo el usuario (el primer paso de Google, Microsoft…).
  const soloUsuario = () => Array.from(document.querySelectorAll('input')).filter(visible).find(pareceUsuario);

  // Como si se escribiera: React y compañía escuchan «input».
  const fijar = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
  function poner(el, valor) {
    fijar.call(el, valor);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }

  // ---- Llenar ----
  let lista = [];
  let pedido = false;
  const llenados = new WeakSet();
  function pedir() {
    if (pedido) return;
    if (!contrasenas().length && !soloUsuario()) return;
    pedido = true;
    enviar({ tipo: 'pedir' });
  }
  function usar(c, pw, u) {
    if (u && c.u) poner(u, c.u);
    if (pw) poner(pw, c.c);
    enviar({ tipo: 'usada', usuario: c.u });
  }
  function llenar(l) {
    lista = Array.isArray(l) ? l : [];
    if (!lista.length) return;
    const pws = contrasenas();
    for (const pw of pws) {
      if (pw.value || llenados.has(pw) || pw.autocomplete === 'new-password') continue;
      const u = usuarioDe(pw);
      // La que ya está escrita, o la más usada.
      const c = (u && u.value && lista.find((x) => x.u === u.value)) || lista[0];
      llenados.add(pw);
      if (u) llenados.add(u);
      if (u && u.value && u.value !== c.u) continue;
      if (u && !u.value) poner(u, c.u);
      poner(pw, c.c);
    }
    if (!pws.length) {
      const u = soloUsuario();
      if (u && !u.value && !llenados.has(u)) {
        llenados.add(u);
        poner(u, lista[0].u);
      }
    }
  }

  // Con varias cuentas: al tocar el campo sale la lista para elegir.
  let host = null;
  let caja = null;
  function cerrarMenu() { if (host) host.style.display = 'none'; }
  function menu(campo) {
    if (lista.length < 2 && !(lista.length === 1 && !campo.value)) return;
    if (!host) {
      host = document.createElement('vortex-claves');
      host.style.cssText = 'all: initial';
      host.style.position = 'fixed';
      host.style.zIndex = '2147483647';
      host.style.display = 'none';
      caja = document.createElement('div');
      const s = caja.style;
      s.cssText = 'all: initial';
      s.display = 'flex';
      s.flexDirection = 'column';
      s.minWidth = '220px';
      s.padding = '6px';
      s.borderRadius = '12px';
      s.background = '#111';
      s.border = '1px solid rgba(255, 255, 255, 0.14)';
      s.boxShadow = '0 10px 30px rgba(0, 0, 0, 0.45)';
      s.font = '13px "Inter", system-ui, sans-serif';
      s.color = '#f2f2f2';
      host.attachShadow({ mode: 'closed' }).append(caja);
    }
    if (!host.isConnected) document.documentElement.appendChild(host);
    caja.replaceChildren();
    const titulo = document.createElement('div');
    titulo.textContent = 'Contraseñas guardadas';
    titulo.style.cssText = 'all: initial; font: 600 11px "Inter", system-ui, sans-serif; color: #9a9a9a; padding: 4px 8px 6px';
    caja.append(titulo);
    const pw = campo.type === 'password' ? campo : contrasenas()[0];
    const u = pw ? usuarioDe(pw) : campo;
    for (const c of lista) {
      const fila = document.createElement('div');
      const fs = fila.style;
      fs.cssText = 'all: initial; display: flex; flex-direction: column; padding: 7px 10px; border-radius: 8px; cursor: pointer';
      const nombre = document.createElement('span');
      nombre.textContent = c.u || '(sin usuario)';
      nombre.style.cssText = 'all: initial; font: 600 13px "Inter", system-ui, sans-serif; color: #f2f2f2';
      const puntos = document.createElement('span');
      puntos.textContent = '••••••••';
      puntos.style.cssText = 'all: initial; font: 11px "Inter", system-ui, sans-serif; color: #8a8a8a';
      fila.append(nombre, puntos);
      fila.addEventListener('mouseenter', () => { fs.background = '#262626'; });
      fila.addEventListener('mouseleave', () => { fs.background = 'none'; });
      fila.addEventListener('mousedown', (e) => {
        e.preventDefault();
        e.stopPropagation();
        usar(c, pw, u);
        cerrarMenu();
      });
      caja.append(fila);
    }
    const r = campo.getBoundingClientRect();
    host.style.left = Math.round(r.left) + 'px';
    host.style.top = Math.round(r.bottom + 4) + 'px';
    host.style.display = 'block';
  }
  document.addEventListener('focusin', (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !lista.length) return;
    if (t.type === 'password' || (llenados.has(t) && esUsuario(t))) menu(t);
  }, true);
  document.addEventListener('focusout', () => setTimeout(cerrarMenu, 150), true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') cerrarMenu(); }, true);
  addEventListener('scroll', cerrarMenu, { passive: true, capture: true });

  // ---- Guardar ----
  let ultima = '';
  let cuando = 0;
  function capturar() {
    const pws = contrasenas().filter((p) => p.value);
    if (pws.length) {
      // Cambio de contraseña: la última es la nueva (la de antes y la nueva repetida van antes).
      const pw = pws[pws.length - 1];
      const u = usuarioDe(pws[0]);
      const m = { tipo: 'guardar', usuario: u ? u.value.trim() : '', contrasena: pw.value };
      const firma = m.usuario + '\u0000' + m.contrasena;
      if (firma === ultima && Date.now() - cuando < 4000) return;
      ultima = firma;
      cuando = Date.now();
      enviar(m);
      return;
    }
    const u = soloUsuario();
    if (u && u.value.trim()) enviar({ tipo: 'usuario', usuario: u.value.trim() });
  }
  const ENVIAR = /entrar|iniciar|acceder|ingresar|continuar|siguiente|registr|crear|guardar|log ?in|sign ?(in|up)|next|submit|continue|save|confirm/i;
  document.addEventListener('submit', capturar, true);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && e.target instanceof HTMLInputElement) capturar();
  }, true);
  document.addEventListener('click', (e) => {
    const b = e.target instanceof Element && e.target.closest('button, input[type=submit], [role=button]');
    if (!b) return;
    if (b.type === 'submit' || ENVIAR.test((b.textContent || '') + ' ' + (b.value || '') + ' ' + (b.getAttribute('aria-label') || ''))) {
      capturar();
    }
  }, true);

  // Los sitios que arman el formulario después (casi todos hoy).
  let esperando = 0;
  new MutationObserver(() => {
    if (esperando) return;
    esperando = setTimeout(() => {
      esperando = 0;
      if (!pedido) pedir();
      else if (lista.length) llenar(lista);
    }, 600);
  }).observe(document.documentElement, { childList: true, subtree: true });

  window.vortexClaves = { llenar };
  pedir();
})();
