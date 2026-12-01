// Vortexine's OS · estilo Windows 11 sobre GNOME (con la barra y el menú de Zorin OS).
// Como en Windows, al entrar se ve el escritorio: GNOME abre la vista de actividades al arrancar, y aquí
// se le dice que no (solo durante el arranque; después la vista funciona como siempre).
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

export default class VortexWindows extends Extension {
    enable() {
        if (!Main.layoutManager._startingUp)
            return;
        this._tenia = Main.sessionMode.hasOverview;
        Main.sessionMode.hasOverview = false;
        this._id = Main.layoutManager.connect('startup-complete', () => this._devolver());
    }

    _devolver() {
        if (this._id) {
            Main.layoutManager.disconnect(this._id);
            this._id = 0;
            Main.sessionMode.hasOverview = this._tenia;
            // Por si la vista ya se abrió (en algunas versiones se abre antes de que se pueda evitar).
            if (Main.overview.visible)
                Main.overview.hide();
        }
    }

    disable() {
        this._devolver();
    }
}
