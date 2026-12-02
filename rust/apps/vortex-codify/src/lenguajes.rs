//! Los lenguajes que conoce Codify: cómo se llaman, qué extensiones usan, con qué definición los colorea
//! KSyntaxHighlighting (más de 300 lenguajes) y, si se pueden correr, con qué comando.
//!
//! La receta para correr es un script de `sh` que recibe el archivo en `$1` y una carpeta temporal en
//! `$2` (para los que se compilan). Así ninguna ruta pasa por comillas a mano.

use std::path::Path;

/// Un lenguaje de la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lenguaje {
    pub id: &'static str,
    pub nombre: &'static str,
    /// Extensiones (sin punto) o nombres de archivo completos (`Makefile`).
    pub extensiones: &'static [&'static str],
    /// El nombre de su definición en KSyntaxHighlighting.
    pub resaltado: &'static str,
    /// El programa que hace falta para correrlo (se busca en el PATH). `""`: Codify lo corre solo.
    pub necesita: &'static str,
    /// El script de `sh` que lo corre (`$1` = archivo, `$2` = carpeta temporal). `""`: no se corre.
    pub receta: &'static str,
    /// Cómo se escribe un comentario de una línea (para «comentar» con Ctrl+/).
    pub comentario: &'static str,
}

const fn l(
    id: &'static str,
    nombre: &'static str,
    extensiones: &'static [&'static str],
    resaltado: &'static str,
    necesita: &'static str,
    receta: &'static str,
    comentario: &'static str,
) -> Lenguaje {
    Lenguaje {
        id,
        nombre,
        extensiones,
        resaltado,
        necesita,
        receta,
        comentario,
    }
}

/// Vex va primero: es la casa.
pub const LENGUAJES: &[Lenguaje] = &[
    l("vex", "Vex", &["vx"], "Vex", "", "", "//"),
    l(
        "python",
        "Python",
        &["py", "pyw"],
        "Python",
        "python3",
        r#"exec python3 -u "$1""#,
        "#",
    ),
    l(
        "rust",
        "Rust",
        &["rs"],
        "Rust",
        "rustc",
        r#"rustc -O --edition 2024 -o "$2/programa" "$1" && exec "$2/programa""#,
        "//",
    ),
    l(
        "c",
        "C",
        &["c", "h"],
        "C",
        "cc",
        r#"cc -O2 -Wall -o "$2/programa" "$1" -lm && exec "$2/programa""#,
        "//",
    ),
    l(
        "cpp",
        "C++",
        &["cpp", "cc", "cxx", "hpp", "hh", "hxx"],
        "C++",
        "c++",
        r#"c++ -O2 -std=c++23 -Wall -o "$2/programa" "$1" && exec "$2/programa""#,
        "//",
    ),
    l(
        "go",
        "Go",
        &["go"],
        "Go",
        "go",
        r#"cd "$(dirname "$1")" && exec go run "$1""#,
        "//",
    ),
    l(
        "javascript",
        "JavaScript",
        &["js", "mjs", "cjs"],
        "JavaScript",
        "node",
        r#"exec node "$1""#,
        "//",
    ),
    l(
        "typescript",
        "TypeScript",
        &["ts", "mts"],
        "TypeScript",
        "deno",
        r#"exec deno run -A "$1""#,
        "//",
    ),
    l(
        "java",
        "Java",
        &["java"],
        "Java",
        "java",
        r#"exec java "$1""#,
        "//",
    ),
    l(
        "kotlin",
        "Kotlin",
        &["kt", "kts"],
        "Kotlin",
        "kotlinc",
        r#"kotlinc "$1" -include-runtime -d "$2/programa.jar" && exec java -jar "$2/programa.jar""#,
        "//",
    ),
    l(
        "csharp",
        "C#",
        &["cs"],
        "C#",
        "dotnet",
        r#"exec dotnet run "$1""#,
        "//",
    ),
    l("lua", "Lua", &["lua"], "Lua", "lua", r#"exec lua "$1""#, "--"),
    l("ruby", "Ruby", &["rb"], "Ruby", "ruby", r#"exec ruby "$1""#, "#"),
    l("php", "PHP", &["php"], "PHP/PHP", "php", r#"exec php "$1""#, "//"),
    l(
        "perl",
        "Perl",
        &["pl", "pm"],
        "Perl",
        "perl",
        r#"exec perl "$1""#,
        "#",
    ),
    l(
        "bash",
        "Bash",
        &["sh", "bash"],
        "Bash",
        "bash",
        r#"exec bash "$1""#,
        "#",
    ),
    l("zsh", "Zsh", &["zsh"], "Zsh", "zsh", r#"exec zsh "$1""#, "#"),
    l(
        "fish",
        "Fish",
        &["fish"],
        "Fish",
        "fish",
        r#"exec fish "$1""#,
        "#",
    ),
    l(
        "zig",
        "Zig",
        &["zig"],
        "Zig",
        "zig",
        r#"cd "$2" && exec zig run "$1""#,
        "//",
    ),
    l(
        "nim",
        "Nim",
        &["nim"],
        "Nim",
        "nim",
        r#"exec nim c -r --hints:off --outdir:"$2" "$1""#,
        "#",
    ),
    l(
        "dart",
        "Dart",
        &["dart"],
        "Dart",
        "dart",
        r#"exec dart run "$1""#,
        "//",
    ),
    l(
        "swift",
        "Swift",
        &["swift"],
        "Swift",
        "swift",
        r#"exec swift "$1""#,
        "//",
    ),
    l(
        "haskell",
        "Haskell",
        &["hs"],
        "Haskell",
        "runghc",
        r#"exec runghc "$1""#,
        "--",
    ),
    l(
        "julia",
        "Julia",
        &["jl"],
        "Julia",
        "julia",
        r#"exec julia "$1""#,
        "#",
    ),
    l(
        "r",
        "R",
        &["r", "R"],
        "R Script",
        "Rscript",
        r#"exec Rscript "$1""#,
        "#",
    ),
    l("qml", "QML", &["qml"], "QML", "qml6", r#"exec qml6 "$1""#, "//"),
    l(
        "html",
        "HTML",
        &["html", "htm"],
        "HTML",
        "xdg-open",
        r#"exec xdg-open "$1""#,
        "",
    ),
    l("css", "CSS", &["css"], "CSS", "", "", ""),
    l("scss", "SCSS", &["scss"], "SCSS", "", "", "//"),
    l("json", "JSON", &["json"], "JSON", "", "", ""),
    l("toml", "TOML", &["toml"], "TOML", "", "", "#"),
    l("yaml", "YAML", &["yaml", "yml"], "YAML", "", "", "#"),
    l("xml", "XML", &["xml", "svg", "ui"], "XML", "", "", ""),
    l(
        "markdown",
        "Markdown",
        &["md", "markdown"],
        "Markdown",
        "",
        "",
        "",
    ),
    l("sql", "SQL", &["sql"], "SQL", "", "", "--"),
    l(
        "make",
        "Makefile",
        &["Makefile", "makefile", "mk"],
        "Makefile",
        "make",
        r#"cd "$(dirname "$1")" && exec make -f "$1""#,
        "#",
    ),
    l(
        "cmake",
        "CMake",
        &["CMakeLists.txt", "cmake"],
        "CMake",
        "",
        "",
        "#",
    ),
    l(
        "dockerfile",
        "Dockerfile",
        &["Dockerfile", "dockerfile"],
        "Dockerfile",
        "",
        "",
        "#",
    ),
    l(
        "ini",
        "INI",
        &["ini", "conf", "desktop", "service"],
        "INI Files",
        "",
        "",
        "#",
    ),
    l("diff", "Diff", &["diff", "patch"], "Diff", "", "", ""),
    l("glsl", "GLSL", &["glsl", "vert", "frag"], "GLSL", "", "", "//"),
    l("texto", "Texto", &["txt", "log"], "None", "", "", ""),
];

/// El lenguaje de un archivo (por su nombre o su extensión). Si no se conoce, `None`: el editor le pide a
/// KSyntaxHighlighting que lo adivine por el nombre (conoce muchos más de los que corre Codify).
pub fn de_ruta(ruta: &Path) -> Option<&'static Lenguaje> {
    let nombre = ruta.file_name()?.to_str()?;
    if let Some(l) = LENGUAJES.iter().find(|l| l.extensiones.contains(&nombre)) {
        return Some(l);
    }
    let ext = ruta.extension()?.to_str()?;
    LENGUAJES
        .iter()
        .find(|l| l.extensiones.iter().any(|e| e.eq_ignore_ascii_case(ext)))
}

pub fn por_id(id: &str) -> Option<&'static Lenguaje> {
    LENGUAJES.iter().find(|l| l.id == id)
}

/// ¿Está ese programa en el PATH?
pub fn en_path(programa: &str) -> bool {
    if programa.is_empty() {
        return true;
    }
    if programa.contains('/') {
        return Path::new(programa).is_file();
    }
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(programa).is_file()))
}

/// Qué pasa si se quiere correr un archivo de este lenguaje.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComoCorrer {
    /// Vex: Codify lo compila con la biblioteca de Vex.
    Vex,
    /// Un script de `sh` con su receta.
    Receta(&'static str),
    /// Se podría, pero falta este programa.
    Falta(&'static str),
    /// Este lenguaje no se corre (CSS, JSON…).
    No,
}

impl Lenguaje {
    pub fn como_correr(&self) -> ComoCorrer {
        if self.id == "vex" {
            ComoCorrer::Vex
        } else if self.receta.is_empty() {
            ComoCorrer::No
        } else if !en_path(self.necesita) {
            ComoCorrer::Falta(self.necesita)
        } else {
            ComoCorrer::Receta(self.receta)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_por_extension_y_nombre() {
        assert_eq!(de_ruta(Path::new("a/principal.vx")).unwrap().id, "vex");
        assert_eq!(de_ruta(Path::new("x.PY")).unwrap().id, "python");
        assert_eq!(de_ruta(Path::new("src/main.rs")).unwrap().id, "rust");
        assert_eq!(de_ruta(Path::new("proyecto/Makefile")).unwrap().id, "make");
        assert_eq!(de_ruta(Path::new("CMakeLists.txt")).unwrap().id, "cmake");
        assert!(de_ruta(Path::new("algo.raro")).is_none());
        assert!(de_ruta(Path::new("sin_extension")).is_none());
    }

    #[test]
    fn ids_unicos_y_recetas_con_programa() {
        let mut ids: Vec<_> = LENGUAJES.iter().map(|l| l.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), LENGUAJES.len());
        for l in LENGUAJES {
            if !l.receta.is_empty() {
                assert!(!l.necesita.is_empty(), "{} corre sin decir qué necesita", l.id);
            }
        }
        assert!(LENGUAJES.len() >= 40);
    }

    #[test]
    fn vex_siempre_se_corre_y_css_nunca() {
        assert_eq!(por_id("vex").unwrap().como_correr(), ComoCorrer::Vex);
        assert_eq!(por_id("css").unwrap().como_correr(), ComoCorrer::No);
        let falso = Lenguaje {
            necesita: "programa-que-no-existe-xyz",
            ..*por_id("python").unwrap()
        };
        assert_eq!(
            falso.como_correr(),
            ComoCorrer::Falta("programa-que-no-existe-xyz")
        );
    }
}
