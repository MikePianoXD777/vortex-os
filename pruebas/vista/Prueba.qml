import QtQuick
import Quickshell
import Quickshell.Io

// Lo justo del shell para abrir la vista: pruebas/vista.sh lo copia junto a Shell.qml y le habla por IPC.
ShellRoot {
    BajoDemanda {
        id: carga
        abierto: VistaController.isVisible
        fuente: Qt.resolvedUrl("vista/Vista.qml")
        soltarTras: 1500
    }
    function panel() {
        for (let i = 0; i < carga.children.length; i++) if (carga.children[i].item !== undefined) return carga.children[i].item;
        return null;
    }
    IpcHandler {
        target: "prueba"
        function alternar(): void { VistaController.alternar(); }
        function alt(orden: string, i: int): void {
            VistaController.orden = orden.split(",");
            VistaController.elegida = VistaController.orden[i];
            VistaController.abrir(true);
        }
        function paso(id: string): void { VistaController.elegida = id; }
        function ir(id: string): void { VistaController.irA(id); VistaController.hide(); }
        function animado(si: bool): void { VistaController.animado = si; }
        function idioma(i: string): void { Config.setSetting("general", Object.assign(Config.getSetting("general", {}), { language: i })); }
        function cerrarVentana(id: string): void { panel().cerrarVentana(id); }
        function estado(): string {
            let p = panel();
            if (!p) return JSON.stringify({ cargada: false });
            return JSON.stringify({ cargada: true, abierta: p.abierta, revelada: p.revelada, visible: p.visible, p: p.p,
                asentada: p.asentada, ids: p.ids, visibles: p.visibles.map(v => v.id), elegida: VistaController.elegida,
                texto: p.texto, escritorios: p.escritorios.length, acomodo: p.acomodo, ancho: p.width, alto: p.height, area: [p.area.x, p.area.y, p.area.width, p.area.height] });
        }
    }
}
