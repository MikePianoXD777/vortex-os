//! La biblioteca estándar de Vex: cada función tiene un nombre en español y otro en inglés.
//! Se pueden llamar como función (`largo(lista)`) o como método (`lista.largo()`).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum B {
    // Pantalla y teclado
    Muestra,
    Escribe,
    LeeLinea,
    // Conversiones
    ATexto,
    AEntero,
    ADecimal,
    // Números
    Abs,
    Raiz,
    Potencia,
    Redondea,
    Piso,
    Min,
    Max,
    Azar,
    // Textos
    Largo,
    Mayusculas,
    Minusculas,
    Contiene,
    Divide,
    Une,
    Recorta,
    Reemplaza,
    EmpiezaCon,
    TerminaCon,
    Lineas,
    Caracteres,
    Parte,
    Repite,
    Busca,
    // Listas y mapas
    Agrega,
    Saca,
    Quita,
    Inserta,
    Ordena,
    Invierte,
    Suma,
    Copia,
    Tiene,
    Llaves,
    Valores,
    // Tareas y canales
    Canal,
    Envia,
    Recibe,
    Cierra,
    EsperaTodas,
    // Archivos
    LeeArchivo,
    EscribeArchivo,
    AgregaArchivo,
    Existe,
    ListaCarpeta,
    BorraArchivo,
    CreaCarpeta,
    // Procesos y sistema
    Ejecuta,
    Sistema,
    Argumentos,
    Entorno,
    Sal,
    AhoraMs,
    Duerme,
    Fecha,
    // Vortexine's
    Notifica,
    Hyprctl,
    VentanaActiva,
    EspacioActual,
}

/// (español, inglés, función, cómo se usa).
pub const TABLA: &[(&str, &str, B, &str)] = &[
    (
        "muestra",
        "print",
        B::Muestra,
        "muestra(a, b, …): escribe los valores en una línea",
    ),
    (
        "escribe",
        "write",
        B::Escribe,
        "escribe(a, …): como muestra, sin saltar de línea",
    ),
    (
        "lee_linea",
        "input",
        B::LeeLinea,
        "lee_linea(\"¿Nombre? \"): lee una línea del teclado",
    ),
    (
        "texto",
        "str",
        B::ATexto,
        "texto(valor): convierte cualquier valor en Texto",
    ),
    (
        "entero",
        "int",
        B::AEntero,
        "entero(valor): convierte un Texto o Decimal en Entero",
    ),
    (
        "decimal",
        "float",
        B::ADecimal,
        "decimal(valor): convierte en Decimal",
    ),
    ("abs", "abs", B::Abs, "abs(n): el valor sin signo"),
    ("raiz", "sqrt", B::Raiz, "raiz(n): la raíz cuadrada"),
    ("potencia", "pow", B::Potencia, "potencia(base, exponente)"),
    (
        "redondea",
        "round",
        B::Redondea,
        "redondea(d): el Entero más cercano",
    ),
    ("piso", "floor", B::Piso, "piso(d): el Entero de abajo"),
    ("min", "min", B::Min, "min(a, b) o min(lista)"),
    ("max", "max", B::Max, "max(a, b) o max(lista)"),
    (
        "azar",
        "random",
        B::Azar,
        "azar(desde, hasta): un Entero al azar, incluidos los dos",
    ),
    (
        "largo",
        "len",
        B::Largo,
        "largo(x): cuántas letras o elementos tiene",
    ),
    ("mayusculas", "upper", B::Mayusculas, "texto.mayusculas()"),
    ("minusculas", "lower", B::Minusculas, "texto.minusculas()"),
    (
        "contiene",
        "contains",
        B::Contiene,
        "texto.contiene(\"x\") o lista.contiene(valor)",
    ),
    (
        "divide",
        "split",
        B::Divide,
        "texto.divide(\",\"): parte el texto en una lista",
    ),
    (
        "une",
        "join",
        B::Une,
        "lista.une(\", \"): junta una lista de textos",
    ),
    (
        "recorta",
        "trim",
        B::Recorta,
        "texto.recorta(): quita los espacios de las orillas",
    ),
    (
        "reemplaza",
        "replace",
        B::Reemplaza,
        "texto.reemplaza(\"a\", \"b\")",
    ),
    (
        "empieza_con",
        "starts_with",
        B::EmpiezaCon,
        "texto.empieza_con(\"x\")",
    ),
    (
        "termina_con",
        "ends_with",
        B::TerminaCon,
        "texto.termina_con(\"x\")",
    ),
    (
        "lineas",
        "lines",
        B::Lineas,
        "texto.lineas(): la lista de sus líneas",
    ),
    (
        "caracteres",
        "chars",
        B::Caracteres,
        "texto.caracteres(): la lista de sus letras",
    ),
    (
        "parte",
        "slice",
        B::Parte,
        "x.parte(desde, hasta): un pedazo de un texto o una lista",
    ),
    ("repite", "repeat", B::Repite, "texto.repite(n)"),
    ("busca", "find", B::Busca, "x.busca(valor): dónde está (o -1)"),
    (
        "agrega",
        "push",
        B::Agrega,
        "lista.agrega(valor): lo pone al final",
    ),
    ("saca", "pop", B::Saca, "lista.saca(): quita y devuelve el último"),
    (
        "quita",
        "remove",
        B::Quita,
        "lista.quita(posición) o mapa.quita(llave)",
    ),
    ("inserta", "insert", B::Inserta, "lista.inserta(posición, valor)"),
    ("ordena", "sort", B::Ordena, "lista.ordena(): de menor a mayor"),
    (
        "invierte",
        "reverse",
        B::Invierte,
        "lista.invierte() o texto.invierte()",
    ),
    ("suma", "sum", B::Suma, "lista.suma(): la suma de los números"),
    ("copia", "copy", B::Copia, "x.copia(): otra lista o mapa igual"),
    ("tiene", "has", B::Tiene, "mapa.tiene(llave)"),
    ("llaves", "keys", B::Llaves, "mapa.llaves(): la lista de llaves"),
    (
        "valores",
        "values",
        B::Valores,
        "mapa.valores(): la lista de valores",
    ),
    (
        "canal",
        "channel",
        B::Canal,
        "canal(): para pasar valores entre tareas",
    ),
    ("envia", "send", B::Envia, "c.envia(valor)"),
    ("recibe", "receive", B::Recibe, "c.recibe(): espera un valor"),
    ("cierra", "close", B::Cierra, "c.cierra(): ya no se enviará nada"),
    (
        "espera_todas",
        "wait_all",
        B::EsperaTodas,
        "espera_todas(): espera a que acaben las tareas",
    ),
    (
        "lee_archivo",
        "read_file",
        B::LeeArchivo,
        "lee_archivo(ruta): todo el archivo como Texto",
    ),
    (
        "escribe_archivo",
        "write_file",
        B::EscribeArchivo,
        "escribe_archivo(ruta, texto)",
    ),
    (
        "agrega_archivo",
        "append_file",
        B::AgregaArchivo,
        "agrega_archivo(ruta, texto): lo pone al final",
    ),
    ("existe", "exists", B::Existe, "existe(ruta)"),
    (
        "lista_carpeta",
        "list_dir",
        B::ListaCarpeta,
        "lista_carpeta(ruta): los nombres de adentro",
    ),
    (
        "borra_archivo",
        "delete_file",
        B::BorraArchivo,
        "borra_archivo(ruta)",
    ),
    (
        "crea_carpeta",
        "make_dir",
        B::CreaCarpeta,
        "crea_carpeta(ruta), con las de en medio",
    ),
    (
        "ejecuta",
        "exec",
        B::Ejecuta,
        "ejecuta(\"comando\"): corre un comando y devuelve lo que escribe",
    ),
    (
        "sistema",
        "system",
        B::Sistema,
        "sistema(\"comando\"): lo corre en la terminal y devuelve su código",
    ),
    (
        "argumentos",
        "args",
        B::Argumentos,
        "argumentos(): lo que se escribió después del programa",
    ),
    (
        "entorno",
        "env",
        B::Entorno,
        "entorno(\"HOME\"): una variable de entorno (o \"\")",
    ),
    ("sal", "exit", B::Sal, "sal(código): termina el programa"),
    (
        "ahora_ms",
        "now_ms",
        B::AhoraMs,
        "ahora_ms(): milisegundos desde 1970",
    ),
    ("duerme", "sleep", B::Duerme, "duerme(ms): espera ese tiempo"),
    ("fecha", "date", B::Fecha, "fecha(): \"2026-12-01 18:30:00\""),
    (
        "notifica",
        "notify",
        B::Notifica,
        "notifica(título, texto): un aviso en el escritorio",
    ),
    (
        "hyprctl",
        "hyprctl",
        B::Hyprctl,
        "hyprctl(\"dispatch workspace 2\"): habla con Hyprland",
    ),
    (
        "ventana_activa",
        "active_window",
        B::VentanaActiva,
        "ventana_activa(): la clase de la ventana enfocada",
    ),
    (
        "espacio_actual",
        "workspace",
        B::EspacioActual,
        "espacio_actual(): el número del escritorio",
    ),
];

pub fn buscar(nombre: &str) -> Option<B> {
    TABLA
        .iter()
        .find(|(es, en, _, _)| *es == nombre || *en == nombre)
        .map(|t| t.2)
}

pub fn uso(b: B) -> &'static str {
    TABLA.iter().find(|t| t.2 == b).map_or("", |t| t.3)
}

pub fn nombre(b: B) -> &'static str {
    TABLA.iter().find(|t| t.2 == b).map_or("", |t| t.0)
}

pub fn todos_los_nombres() -> Vec<&'static str> {
    TABLA.iter().flat_map(|t| [t.0, t.1]).collect()
}
