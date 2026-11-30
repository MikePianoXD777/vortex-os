pragma Singleton
// Íconos de trazo (24x24) como SVG en línea: se ven igual en cualquier equipo. Los de Vortexine's
// (los mismos de App Installer) más los del reproductor.
import QtQuick

QtObject {
    readonly property var trazos: ({
        "play": "M7 4.5v15l12.5-7.5z",
        "pausa": "M8 5v14M16 5v14",
        "siguiente": "M5 5.5v13l9.5-6.5zM18.5 5v14",
        "anterior": "M19 5.5v13L9.5 12zM5.5 5v14",
        "aleatorio": "M16 3h5v5M4 20L21 3M21 16v5h-5M15 15l6 6M4 4l5 5",
        "repetir": "M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3",
        "volumen": "M11 5L6 9H2v6h4l5 4zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14",
        "silencio": "M11 5L6 9H2v6h4l5 4zM22 9l-6 6M16 9l6 6",
        "musica": "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
        "playlist": "M4 6h12M4 11h12M4 16h7M15 20a2 2 0 1 0 0-.01M17 20V12l4-1",
        "mas": "M12 5v14M5 12h14",
        "ecualizador": "M6 4v16M12 4v16M18 4v16M3.5 8h5M9.5 15h5M15.5 10h5",
        "ajustes": "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4",
        "audifonos": "M3.5 18v-5.5a8.5 8.5 0 0 1 17 0V18M20.5 18a2.5 2.5 0 0 1-2.5 2.5h-1v-6h3.5zM3.5 18A2.5 2.5 0 0 0 6 20.5h1v-6H3.5z",
        "bocina": "M6 3h12v18H6zM12 13.5a2.5 2.5 0 1 0 0 .01M12 7h.01",
        "aleatorioPlay": "M7 4.5v15l12.5-7.5z",
        "mas_playlist": "M4 6h12M4 11h12M4 16h7M18 13v8M14 17h8",
        "derecha": "M9 5l7 7-7 7",
        "buscar": "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
        "cerrar": "M6 6l12 12M18 6L6 18",
        "descargar": "M12 3v12m0 0l-4-4m4 4l4-4M4 20h16",
        "resumen": "M5 20V11M12 20V4M19 20v-7M3 20h18",
        "radio": "M12 10.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zM8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.5 5.5a9.5 9.5 0 0 0 0 13M18.5 5.5a9.5 9.5 0 0 1 0 13",
        "abrir": "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6",
        "papelera": "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
        "alerta": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 8v5M12 16h.01",
        "visto": "M5 12.5l4.5 4.5L19 7.5",
        "enlace": "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
        "info": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5h.01",
        "carpeta": "M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8.5A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z",
        "archivo": "M6 3h8l5 5v13H6zM14 3v5h5",
        "girar": "M20 12a8 8 0 1 1-2.3-5.7",
        "pregunta": "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17h.01",
        "mas_puntos": "M5 12h.01M12 12h.01M19 12h.01",
        "editar": "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4",
        "letra": "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM19 11a7 7 0 0 1-14 0M12 18v3M9 21h6",
        "atras": "M15 5l-7 7 7 7",
        "corazon": "M12 20.3l-1.2-1.1C6.2 15.1 3 12.2 3 8.6 3 5.8 5.2 3.6 8 3.6c1.6 0 3.1.7 4 1.9.9-1.2 2.4-1.9 4-1.9 2.8 0 5 2.2 5 5 0 3.6-3.2 6.5-7.8 10.6z",
        "corazonLleno": "M12 20.3l-1.2-1.1C6.2 15.1 3 12.2 3 8.6 3 5.8 5.2 3.6 8 3.6c1.6 0 3.1.7 4 1.9.9-1.2 2.4-1.9 4-1.9 2.8 0 5 2.2 5 5 0 3.6-3.2 6.5-7.8 10.6z",
        "cola": "M3 6h13M3 11h13M3 16h8M16 14.5l5 3-5 3z",
        "despertador": "M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM12 9v4l2.5 2M3 6l3-3M21 6l-3-3",
        "practicar": "M7 21h10L14 3h-4zM12 16l6-9M9 17h6",
        "luna": "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z",
        "mini": "M3 5h18v14H3zM12 12h6v4h-6z",
        "inicio": "M3 11l9-7.5L21 11M5.5 9.5V20h4.5v-6h4v6h4.5V9.5",
        "biblioteca": "M4 4v16M9 4v16M14.5 5.5l5 14",
        "chispa": "M12 3l1.9 5.6L19.5 10.5l-5.6 1.9L12 18l-1.9-5.6L4.5 10.5l5.6-1.9zM19 16.5l.7 2 2 .7-2 .7-.7 2-.7-2-2-.7 2-.7z",
        "aparatos": "M2.5 5.5h13v9h-13zM9 14.5V18M6 18h6M18 8.5h3.5v11H18zM19.5 17.5h.01",
        "lista": "M4 6h16M4 12h16M4 18h16",
        "cuadricula": "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
        "usuario": "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20a7.5 7.5 0 0 1 15 0"
    })

    function _hex(c) {
        function h(v) { var s = Math.round(v * 255).toString(16); return s.length < 2 ? "0" + s : s }
        return "#" + h(c.r) + h(c.g) + h(c.b)
    }

    function uri(nombre, color, trazo) {
        var d = trazos[nombre] || trazos["pregunta"]
        var relleno = (nombre === "play" || nombre === "chispa" || nombre === "siguiente" || nombre === "anterior" || nombre === "corazonLleno") ? _hex(color) : "none"
        var svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="' + relleno + '" stroke="' + _hex(color)
                + '" stroke-width="' + (trazo || 2) + '" stroke-linecap="round" stroke-linejoin="round"><path d="' + d + '"/></svg>'
        return "data:image/svg+xml;utf8," + encodeURIComponent(svg)
    }
}
