// Cómo decide el lanzador qué va primero (Launcher.qml). El escalón manda: qué tan bien coincide lo
// escrito (nombre exacto, principio de una palabra o siglas, en medio, palabras clave, error de dedo,
// descripción, letras salteadas); el uso solo desempata dentro del mismo escalón. Antes se sumaban
// los dos, y una app muy usada que coincidía apenas le ganaba a la que se escribió completa.
// Sin .pragma library para que pruebas/lanzador-busqueda.sh lo cargue con node.

// Minúsculas y sin acentos: «musica» encuentra «Música»
function normalizar(t) {
    return String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").trim();
}

// Cómo más se le puede decir a una app según su categoría, en español e inglés
var CATEGORIAS = {
    "WebBrowser": "navegador browser internet web",
    "TerminalEmulator": "terminal consola console",
    "FileManager": "archivos files explorador explorer carpetas folders",
    "TextEditor": "editor texto text bloc",
    "Settings": "ajustes configuracion settings preferencias",
    "Calculator": "calculadora calculator",
    "Music": "musica music",
    "Audio": "audio sonido sound",
    "Video": "video videos peliculas movies",
    "Player": "reproductor player",
    "Photography": "fotos photos imagenes images",
    "Viewer": "visor viewer",
    "Game": "juego juegos game games",
    "Email": "correo mail email",
    "Chat": "chat mensajes messages",
    "InstantMessaging": "chat mensajes messages",
    "IDE": "programar codigo code"
};

function palabras(t) {
    return t.split(/[^a-z0-9ñ+#]+/).filter(function (p) { return p !== ""; });
}

// Lo que se calcula una sola vez por app: {nombre, nombreCrudo, descripcion, extra, id, categorias}
function indice(app) {
    // «LibreOffice» también cuenta como «libre office»
    var separado = String(app.nombre || "").replace(/([a-z0-9])([A-Z])/g, "$1 $2");
    var n = normalizar(app.nombre);
    var partes = palabras(n);
    var deSeparado = palabras(normalizar(separado));
    var todas = partes.concat(deSeparado.filter(function (p) { return partes.indexOf(p) < 0; }));
    var id = normalizar(app.id).replace(/\.desktop$/, "");
    var idFin = id.split(".").pop();
    var extra = [app.extra || "", idFin];
    var cats = app.categorias || [];
    for (var i = 0; i < cats.length; i++)
        if (CATEGORIAS.hasOwnProperty(cats[i])) extra.push(CATEGORIAS[cats[i]]);
    var terminos = normalizar(extra.join(" "));
    return {
        n: n,
        junto: partes.join(""),
        palabras: todas,
        siglas: deSeparado.map(function (p) { return p[0]; }).join(""),
        idFin: idFin,
        terminos: terminos,
        palabrasTerminos: palabras(terminos),
        desc: normalizar(app.descripcion)
    };
}

// Distancia de edición (cambiar, quitar, poner o voltear dos letras), cortando en «tope»
function distancia(a, b, tope) {
    if (Math.abs(a.length - b.length) > tope) return tope + 1;
    var antes = null, ant = [], act, i, j;
    for (j = 0; j <= b.length; j++) ant.push(j);
    for (i = 1; i <= a.length; i++) {
        act = [i];
        var menor = i;
        for (j = 1; j <= b.length; j++) {
            var v = Math.min(ant[j] + 1, act[j - 1] + 1, ant[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
            if (antes && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, antes[j - 2] + 1);
            act.push(v);
            if (v < menor) menor = v;
        }
        if (menor > tope) return tope + 1;
        antes = ant;
        ant = act;
    }
    return ant[b.length];
}

// ¿«q» es «palabra» (o su principio) con uno o dos errores de dedo?
function conErrores(q, palabra) {
    if (q.length < 4) return false;
    var tope = q.length >= 8 ? 2 : 1;
    if (palabra[0] !== q[0] && palabra[1] !== q[0] && palabra[0] !== q[1]) return false;
    for (var largo = q.length - tope; largo <= q.length + tope; largo++) {
        if (distancia(q, palabra.slice(0, largo), tope) <= tope) return true;
    }
    return false;
}

function empiezaAlguna(lista, p) {
    for (var i = 0; i < lista.length; i++) if (lista[i].lastIndexOf(p, 0) === 0) return true;
    return false;
}

function salteadas(q, texto) {
    var i = 0;
    for (var j = 0; i < q.length && j < texto.length; j++) if (q[i] === texto[j]) i++;
    return i === q.length;
}

// 0 = no coincide. «q» ya viene normalizada y no está vacía; «x» es lo que devolvió indice().
function escalon(q, x) {
    var qj = q.replace(/[^a-z0-9ñ+#]+/g, "") || q;
    if (x.n === q || x.junto === qj || x.idFin === q) return 6;
    var trozos = q.split(/\s+/);
    var todosDelNombre = trozos.every(function (t) { return empiezaAlguna(x.palabras, t); });
    if (x.n.lastIndexOf(q, 0) === 0 || x.junto.lastIndexOf(qj, 0) === 0 || todosDelNombre
        || (qj.length >= 2 && x.siglas.lastIndexOf(qj, 0) === 0)) return 5;
    if (x.n.indexOf(q) >= 0 || (qj.length >= 3 && x.junto.indexOf(qj) >= 0)) return 4;
    if (trozos.every(function (t) {
        return empiezaAlguna(x.palabrasTerminos, t) || empiezaAlguna(x.palabras, t);
    })) return 3;
    for (var i = 0; i < x.palabras.length; i++) if (conErrores(qj, x.palabras[i])) return 2.5;
    if (conErrores(qj, x.junto)) return 2.5;
    if (q.length >= 3 && (x.desc.indexOf(q) >= 0 || x.terminos.indexOf(q) >= 0)) return 2;
    if (qj.length >= 2 && salteadas(qj, x.junto)) return 1;
    return 0;
}

// Menor que los puntajes de cálculos, comandos y recordatorios (desde 9 000 000)
function puntaje(esc, uso) {
    return Math.round(esc * 1000000) + Math.min(999999, Math.max(0, Math.round(uso || 0)));
}

// Los emojis vienen en inglés: lo que más se busca en español
var EMOJI_ES = {
    "corazon": "heart", "cara": "face", "risa": "joy", "reir": "laugh", "feliz": "happy", "sonrisa": "smile",
    "triste": "sad", "llorar": "cry", "llanto": "cry", "enojado": "angry", "enojo": "angry", "amor": "love",
    "beso": "kiss", "guino": "wink", "miedo": "fear", "sorpresa": "surprised", "pensar": "thinking",
    "dormir": "sleep", "sueno": "sleep", "enfermo": "sick", "lentes": "glasses", "fuego": "fire",
    "estrella": "star", "sol": "sun", "luna": "moon", "lluvia": "rain", "nube": "cloud", "rayo": "lightning",
    "nieve": "snow", "agua": "water", "flor": "flower", "arbol": "tree", "planta": "plant",
    "perro": "dog", "gato": "cat", "pajaro": "bird", "pez": "fish", "caballo": "horse", "vaca": "cow",
    "cerdo": "pig", "mono": "monkey", "raton": "mouse", "oso": "bear", "leon": "lion", "tigre": "tiger",
    "serpiente": "snake", "mariposa": "butterfly", "calavera": "skull", "fantasma": "ghost", "payaso": "clown",
    "caca": "poo", "mano": "hand", "manos": "hands", "dedo": "finger", "pulgar": "thumbs", "bien": "thumbs up",
    "aplauso": "clap", "saludo": "wave", "rezar": "folded", "gracias": "folded", "fuerza": "biceps",
    "ojo": "eye", "ojos": "eyes", "fiesta": "party", "cumpleanos": "birthday", "regalo": "gift",
    "pastel": "cake", "comida": "food", "pizza": "pizza", "hamburguesa": "hamburger", "cafe": "coffee",
    "cerveza": "beer", "fruta": "fruit", "manzana": "apple", "carro": "car", "coche": "car",
    "avion": "airplane", "barco": "ship", "bici": "bicycle", "casa": "house", "escuela": "school",
    "telefono": "phone", "computadora": "computer", "libro": "book", "lapiz": "pencil", "dinero": "money",
    "musica": "music", "juego": "game", "futbol": "soccer", "balon": "ball", "cohete": "rocket",
    "reloj": "clock", "tiempo": "clock", "campana": "bell", "llave": "key", "candado": "lock",
    "bandera": "flag", "cruz": "cross", "palomita": "check", "tache": "cross mark", "flecha": "arrow",
    "pregunta": "question", "advertencia": "warning", "prohibido": "prohibited", "cien": "hundred",
    "rojo": "red", "azul": "blue", "verde": "green", "amarillo": "yellow", "negro": "black", "blanco": "white"
};

// Lo escrito en español, en inglés; "" si no hay nada que traducir. También con la palabra a medias
// (4 letras o más): «coraz» ya cuenta.
function emojiEnIngles(consulta) {
    var cambio = false;
    var fuera = normalizar(consulta).split(/\s+/).map(function (p) {
        if (EMOJI_ES.hasOwnProperty(p)) { cambio = true; return EMOJI_ES[p]; }
        if (p.length >= 4) {
            for (var k in EMOJI_ES) if (k.lastIndexOf(p, 0) === 0) { cambio = true; return EMOJI_ES[k]; }
        }
        return p;
    });
    return cambio ? fuera.join(" ") : "";
}
