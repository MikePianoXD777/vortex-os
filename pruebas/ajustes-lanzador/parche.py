# Lo usa generar.sh: a una COPIA del shell le pone un «idioma» donde cada texto es su propia clave y hace
# que Ajustes, al armar su índice, pruebe cada interruptor y diga qué ajuste movió (renglones PERILLA).
import re,sys,json
d=sys.argv[1]
# «idioma» donde cada texto es su propia clave
en=json.load(open(d+'/shell/src/assets/languages/en.json'))
def k(o,p=''): return {a:(k(b,p+a+'.') if isinstance(b,dict) else (p+a)) for a,b in o.items()}
json.dump(k(en),open(d+'/shell/src/assets/languages/clave.json','w'))
f=d+'/shell/src/quickshell/guide/GuidePopup.qml'; s=open(f).read()
s=s.replace('''    function crawlSearchStep() {''','''    property var cola: []
    property var vistos: ({})
    property int paso: 0
    property var ctx: null
    function esFila(o) { return o && o.effectiveSettingId !== undefined; }
    function perillas(o, sal, raiz) {
        if (!o || (!raiz && esFila(o))) return;
        if (o.toggleSound !== undefined && o.checked !== undefined) { sal.push(o); return; }
        let h = o.children || []; for (let i = 0; i < h.length; i++) perillas(h[i], sal, false);
    }
    function aplanar(o, p, sal) { for (let k in o) { let v = o[k]; if (v !== null && typeof v === "object" && !Array.isArray(v)) aplanar(v, p + k + ".", sal); else sal[p + k] = JSON.stringify(v); } return sal; }
    function dif(a, b) { let x = aplanar(a, "", {}), y = aplanar(b, "", {}), r = []; for (let k in Object.assign({}, x, y)) if (x[k] !== y[k]) r.push([k, x[k], y[k]]); return r; }
    function sin(o, ruta) { let c = JSON.parse(JSON.stringify(o)), p = ruta.split("."), q = c; for (let i = 0; i < p.length - 1; i++) { q = q[p[i]]; if (!q) return c; } delete q[p[p.length - 1]]; return c; }
    Timer { id: sonda; interval: 220; repeat: false; onTriggered: root.probar() }
    function encolar() {
        for (let k in searchIndexMap) { let it = searchIndexMap[k]; if (!it.target || vistos[k]) continue; vistos[k] = true;
            let p = []; perillas(it.target, p, true); if (p.length === 1) cola.push({ k: k, t: p[0] }); }
    }
    function probar() {
        if (ctx === null) { if (cola.length === 0) { crawlDeVerdad(); return; } ctx = cola.shift(); ctx.antes = JSON.parse(JSON.stringify(Config.rawSettings)); ctx.c = ctx.t.checked; paso = 0; }
        let x = ctx, r = { k: x.k, c: x.c };
        if (paso === 0) { x.t.toggled(!x.c); paso = 1; }
        else if (paso === 1) { x.n = (x.n || 0) + 1; if (x.n < 5 && dif(x.antes, Config.rawSettings).length === 0) { sonda.restart(); return; }
            x.r = x.t.checked; x.medio = JSON.parse(JSON.stringify(Config.rawSettings)); x.n = 0; paso = 11; x.t.toggled(x.c); }
        else if (paso === 11) { x.d = dif(x.medio, Config.rawSettings).map(e => [e[0], e[2], e[1]]); x.n++; if (x.n < 5 && x.d.length === 0) { sonda.restart(); return; }
            Config.replaceSettings(x.antes); paso = 2;
            if (x.d.length !== 1) { console.warn("PERILLA " + JSON.stringify({ k: x.k, c: x.c, d: x.d })); ctx = null; } }
        else if (paso === 2) { x.vuelve = x.t.checked; Config.setSetting(x.d[0][0], JSON.parse(x.d[0][2])); paso = 3; }
        else if (paso === 3) { x.sigue = x.t.checked === !x.c; Config.replaceSettings(sin(x.antes, x.d[0][0])); paso = 4; }
        else { console.warn("PERILLA " + JSON.stringify({ k: x.k, c: x.c, d: x.d, refleja: x.r === !x.c, vuelve: x.vuelve === x.c, sigue: x.sigue, fabrica: x.t.checked })); Config.replaceSettings(x.antes); ctx = null; }
        sonda.restart();
    }
    // Las tarjetas de los monitores tardan en salir
    Timer { id: reposa; interval: 1500; repeat: false; onTriggered: { root.encolar(); root.grupos(); sonda.restart(); } }
    function grupos() {
        for (let k in searchIndexMap) { let p = searchIndexMap[k].target; if (!p) continue; p = p.parent;
            while (p) { if (p.isGroupSubWrapper && p.ownerGroup && p.ownerGroup.title) { console.warn("GRUPO " + JSON.stringify([k, p.ownerGroup.title])); break; } p = p.parent; } }
    }
    function crawlSearchStep() { if (searchLoadCursor > 0) reposa.restart(); else crawlDeVerdad(); }
    function crawlDeVerdad() {''',1)
s=s.replace('''            searchIndexReady = true;
            rebuildSearchIndex();
            return;''','''            searchIndexReady = true;
            rebuildSearchIndex();
            console.warn("LISTO");
            return;''',1)
open(f,'w').write(s)
