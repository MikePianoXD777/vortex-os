// Vortex Scanner: lee la página ya armada (después de su JavaScript). Corre en el mundo aislado
// «vortex» (la página no lo ve) como cuerpo de una función asíncrona y devuelve un JSON con:
// - html: una copia del documento sin <script>, con las direcciones de imágenes, estilos e íconos en
//   absoluto (luego la app las cambia por las copias locales);
// - recursos: [dirección, tipo] para bajar;
// - analisis: colores, letras, medidas, tecnologías y estructura de lo que se ve.

const abs = (u, base) => {
  try {
    const x = new URL(String(u).trim(), base || document.baseURI);
    if (x.protocol !== 'http:' && x.protocol !== 'https:') return null;
    x.hash = '';
    return x.href;
  } catch (e) {
    return null;
  }
};
const recursos = new Map();
const agregar = (u, tipo) => {
  const a = abs(u);
  if (a && !recursos.has(a)) recursos.set(a, tipo);
  return a;
};
const arreglarCss = (texto, base) =>
  String(texto || '').replace(/url\(\s*(['"]?)([^'")]*)\1\s*\)/g, (m, q, u) => {
    if (/^\s*(data|blob):/i.test(u) || !u.trim()) return m;
    const a = abs(u, base);
    if (!a) return m;
    if (!recursos.has(a)) recursos.set(a, 'recurso');
    return 'url("' + a + '")';
  });

// ---- La copia del documento ----
const raiz = document.documentElement;
const clon = raiz.cloneNode(true);
const orig = [raiz, ...raiz.querySelectorAll('*')];
const copia = [clon, ...clon.querySelectorAll('*')];
const quitar = [];
for (let i = 0; i < orig.length && i < copia.length; i++) {
  const o = orig[i];
  const c = copia[i];
  const tag = o.tagName;
  if (tag === 'SCRIPT' || tag === 'BASE') {
    quitar.push(c);
    continue;
  }
  if (c.hasAttribute && c.hasAttribute('style')) {
    c.setAttribute('style', arreglarCss(c.getAttribute('style')));
  }
  if (tag === 'IMG') {
    const src = o.currentSrc || o.src || o.dataset.src || o.dataset.lazySrc || o.getAttribute('data-original');
    const a = src && agregar(src, 'img');
    if (a) c.setAttribute('src', a);
    c.removeAttribute('srcset');
    c.removeAttribute('sizes');
    c.removeAttribute('loading');
    c.removeAttribute('decoding');
  } else if (tag === 'SOURCE') {
    if (o.parentElement && o.parentElement.tagName === 'PICTURE') {
      quitar.push(c);
    } else if (o.getAttribute('src')) {
      const a = abs(o.getAttribute('src'));
      if (a) c.setAttribute('src', a);
    }
  } else if (tag === 'VIDEO' || tag === 'AUDIO') {
    if (o.poster) {
      const a = agregar(o.poster, 'img');
      if (a) c.setAttribute('poster', a);
    }
    const s = o.getAttribute('src');
    if (s && !/^blob:/i.test(o.src)) {
      const a = abs(s);
      if (a) c.setAttribute('src', a);
    } else if (s) {
      c.removeAttribute('src');
    }
  } else if (tag === 'LINK') {
    const rel = (o.getAttribute('rel') || '').toLowerCase();
    if (/stylesheet/.test(rel) && o.href) {
      const a = agregar(o.href, 'css');
      if (a) c.setAttribute('href', a);
      c.removeAttribute('integrity');
      c.removeAttribute('crossorigin');
      c.removeAttribute('media') ;
      if (o.media && o.media !== 'all' && o.media !== 'print') c.setAttribute('media', o.media);
    } else if (/icon/.test(rel) && o.href) {
      const a = agregar(o.href, 'img');
      if (a) c.setAttribute('href', a);
    } else if (/preload|prefetch|modulepreload|preconnect|dns-prefetch|manifest/.test(rel)) {
      quitar.push(c);
    }
  } else if (tag === 'STYLE') {
    let texto = o.textContent || '';
    try {
      // Los estilos que se ponen con insertRule (styled-components, emotion…) no están en el texto.
      const reglas = [...o.sheet.cssRules].map((r) => r.cssText).join('\n');
      if (reglas.length > texto.length) texto = reglas;
    } catch (e) {}
    c.textContent = arreglarCss(texto, document.baseURI);
  } else if (tag === 'A' || tag === 'AREA') {
    const h = o.getAttribute('href');
    if (h && !h.startsWith('#')) {
      const a = abs(h);
      if (a) c.setAttribute('href', a);
    }
  } else if (tag === 'IFRAME' || tag === 'EMBED') {
    const s = o.getAttribute('src');
    const a = s && abs(s);
    if (a) c.setAttribute('src', a);
  } else if (tag === 'FORM') {
    const s = o.getAttribute('action');
    const a = s && abs(s);
    if (a) c.setAttribute('action', a);
  } else if (tag === 'image' || tag === 'use') {
    const h = o.getAttribute('href') || o.getAttribute('xlink:href');
    if (h && !h.startsWith('#') && !/^data:/i.test(h)) {
      const a = agregar(h, 'img');
      if (a) {
        c.setAttribute('href', a);
        c.removeAttribute('xlink:href');
      }
    }
  }
  // Sin los atributos de eventos (no hay JavaScript que los atienda).
  if (c.attributes) {
    for (const at of [...c.attributes]) {
      if (/^on/i.test(at.name)) c.removeAttribute(at.name);
    }
  }
}
for (const q of quitar) q.remove();
// Las hojas puestas con CSSOM sin <style> (adoptedStyleSheets): van al final de <head>.
try {
  const extra = (document.adoptedStyleSheets || []).map((h) => [...h.cssRules].map((r) => r.cssText).join('\n')).join('\n');
  if (extra) {
    const st = document.createElement('style');
    st.textContent = arreglarCss(extra, document.baseURI);
    (clon.querySelector('head') || clon).appendChild(st);
  }
} catch (e) {}
const doctype = document.doctype ? new XMLSerializer().serializeToString(document.doctype) : '<!DOCTYPE html>';
const html = doctype + '\n' + clon.outerHTML;

// ---- El análisis de lo que se ve ----
const cuentas = {};
const contar = (k, v) => {
  if (!v) return;
  const m = (cuentas[k] = cuentas[k] || new Map());
  m.set(v, (m.get(v) || 0) + 1);
};
let flex = 0;
let grid = 0;
let animaciones = 0;
const visibles = orig.filter((el) => el.tagName !== 'SCRIPT' && el.tagName !== 'STYLE').slice(0, 8000);
for (const el of visibles) {
  const r = el.getBoundingClientRect();
  if (r.width === 0 && r.height === 0) continue;
  const s = getComputedStyle(el);
  if (s.visibility === 'hidden' || s.display === 'none') continue;
  const tieneTexto = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
  if (tieneTexto) {
    contar('colores', s.color);
    contar('familias', s.fontFamily);
    contar('tamanos', s.fontSize);
    contar('pesos', s.fontWeight);
    contar('alturas', s.lineHeight);
  }
  if (s.backgroundColor !== 'rgba(0, 0, 0, 0)' && s.backgroundColor !== 'transparent') contar('fondos', s.backgroundColor);
  if (/gradient/.test(s.backgroundImage)) contar('degradados', s.backgroundImage.slice(0, 200));
  if (parseFloat(s.borderTopWidth) > 0 && s.borderTopStyle !== 'none') contar('bordes', s.borderTopColor);
  if (s.borderRadius && s.borderRadius !== '0px') contar('radios', s.borderRadius);
  if (s.boxShadow && s.boxShadow !== 'none') contar('sombras', s.boxShadow.slice(0, 160));
  for (const v of [s.paddingTop, s.paddingLeft, s.marginTop, s.marginBottom, s.rowGap, s.columnGap]) {
    if (v && v !== '0px' && v !== 'normal' && v !== 'auto') contar('espacios', v);
  }
  if (s.transitionDuration && s.transitionDuration !== '0s') contar('transiciones', s.transitionProperty + ' ' + s.transitionDuration + ' ' + s.transitionTimingFunction);
  if (s.display.includes('flex')) flex++;
  if (s.display.includes('grid')) grid++;
  if (s.animationName && s.animationName !== 'none') animaciones++;
}
// 28.799999px → 28.8px (lo demás, igual); se juntan los que quedan iguales.
const redondo = (v) => String(v).replace(/-?\d+\.\d+(?=px)/g, (x) => String(Math.round(parseFloat(x) * 10) / 10));
const top = (k, n) => {
  const m = new Map();
  for (const [v, c] of cuentas[k] || new Map()) {
    const r = redondo(v);
    m.set(r, (m.get(r) || 0) + c);
  }
  return [...m].sort((a, b) => b[1] - a[1]).slice(0, n);
};

// Variables CSS de la raíz (las que define el sitio).
const variables = [];
try {
  const rs = getComputedStyle(raiz);
  for (let i = 0; i < rs.length && variables.length < 80; i++) {
    const p = rs[i];
    if (p.startsWith('--')) variables.push([p, rs.getPropertyValue(p).trim().slice(0, 120)]);
  }
} catch (e) {}

// Tecnologías.
const fuente = raiz.outerHTML.slice(0, 3000000);
const srcs = [...document.scripts].map((s) => s.src).join(' ');
const clases = [...document.querySelectorAll('[class]')].slice(0, 4000).map((e) => e.getAttribute('class')).join(' ');
const tec = [];
const si = (c, n) => { if (c) tec.push(n); };
si(document.querySelector('#__next, script#__NEXT_DATA__') || /\/_next\//.test(srcs), 'Next.js (React)');
si(!tec.length && (document.querySelector('[data-reactroot]') || /react(-dom)?[.@-]/.test(srcs)), 'React');
si(document.querySelector('#__nuxt') || /\/_nuxt\//.test(srcs), 'Nuxt (Vue)');
si(!/Nuxt/.test(tec.join()) && (document.querySelector('[data-v-app]') || /\sdata-v-[0-9a-f]{6,}/.test(fuente)), 'Vue');
si(/\ssvelte-[a-z0-9]{5,}/.test(clases) || /\/_app\/immutable\//.test(srcs), 'Svelte / SvelteKit');
si(document.querySelector('[ng-version]'), 'Angular');
si(document.querySelector('astro-island') || /\/_astro\//.test(fuente), 'Astro');
si(/\/wp-content\/|\/wp-includes\//.test(fuente), 'WordPress');
si(document.querySelector('html[data-wf-page]'), 'Webflow');
si(document.querySelector('[data-framer-name]') || /framerusercontent\.com/.test(fuente), 'Framer');
si(/static\.wixstatic\.com/.test(fuente), 'Wix');
si(/cdn\.shopify\.com/.test(fuente), 'Shopify');
si(/squarespace/.test(fuente), 'Squarespace');
si(/(^|\s)(sm|md|lg|xl):[a-z-]+/.test(clases) && /(^|\s)(p|px|py|m|mx|my|mt|mb|gap)-\d/.test(clases), 'Tailwind CSS');
si(/bootstrap(\.min)?\.(css|js)/.test(fuente) || /(^|\s)col-(sm|md|lg)-\d/.test(clases), 'Bootstrap');
si(/jquery/i.test(srcs), 'jQuery');
si(/gsap|ScrollTrigger|TweenMax/i.test(srcs), 'GSAP');
si(/three(\.module)?(\.min)?\.js|\/three@|three\.core/i.test(srcs), 'Three.js');
si(/lenis/i.test(srcs) || document.documentElement.classList.contains('lenis'), 'Lenis (scroll suave)');
si(/swiper/i.test(srcs + clases.slice(0, 20000)), 'Swiper');
si(/fonts\.googleapis\.com/.test(fuente), 'Google Fonts');
si(/use\.typekit\.net/.test(fuente), 'Adobe Fonts');
si(/googletagmanager|google-analytics/.test(fuente), 'Google Analytics / Tag Manager');
si(document.querySelectorAll('canvas').length > 0, 'Canvas (' + document.querySelectorAll('canvas').length + ')');
const gen = document.querySelector('meta[name="generator"]');
if (gen && gen.content) tec.push('Generador: ' + gen.content);

// Fuentes cargadas.
const fuentes = [];
try {
  for (const f of document.fonts) {
    if (f.status === 'loaded') {
      const t = f.family.replace(/["']/g, '') + ' ' + f.weight + (f.style !== 'normal' ? ' ' + f.style : '');
      if (!fuentes.includes(t)) fuentes.push(t);
    }
  }
} catch (e) {}

// Estructura.
const encabezados = [...document.querySelectorAll('h1, h2, h3')]
  .filter((h) => h.textContent.trim())
  .slice(0, 60)
  .map((h) => [Number(h.tagName[1]), h.textContent.trim().replace(/\s+/g, ' ').slice(0, 110)]);
const piezas = ['header', 'nav', 'main', 'section', 'article', 'aside', 'footer', 'form', 'img', 'svg', 'video', 'iframe', 'a', 'button', 'input']
  .map((t) => [t, document.getElementsByTagName(t).length])
  .filter((x) => x[1] > 0);
const meta = (sel) => (document.querySelector(sel) || {}).content || '';

return JSON.stringify({
  html,
  recursos: [...recursos].slice(0, 600),
  analisis: {
    titulo: document.title || '',
    descripcion: meta('meta[name="description"]'),
    idioma: raiz.lang || '',
    imagen_social: meta('meta[property="og:image"]'),
    color_tema: meta('meta[name="theme-color"]'),
    ancho: Math.round(raiz.scrollWidth),
    alto: Math.round(Math.max(raiz.scrollHeight, document.body ? document.body.scrollHeight : 0)),
    colores: top('colores', 12),
    fondos: top('fondos', 12),
    bordes: top('bordes', 8),
    familias: top('familias', 8),
    tamanos: top('tamanos', 14),
    pesos: top('pesos', 8),
    alturas: top('alturas', 8),
    radios: top('radios', 10),
    sombras: top('sombras', 8),
    espacios: top('espacios', 14),
    degradados: top('degradados', 6),
    transiciones: top('transiciones', 8),
    fuentes_cargadas: fuentes.slice(0, 30),
    tecnologias: tec,
    encabezados,
    piezas,
    flex,
    grid,
    animaciones,
    variables,
  },
});
