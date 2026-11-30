// Vortexine's OS · Windows 11: barra abajo con Inicio y las apps al centro, bandeja y reloj a la derecha.
// Como Windows 11 (Microsoft), a la manera de Win11OS (yeyushengfan258) y Wubuntu; con los colores de Vortex.
// El fondo de Vortexine's OS en todos los escritorios.
function fondoVortex() {
    var ds = desktopsForActivity(currentActivity());
    for (var i = 0; i < ds.length; i++) {
        ds[i].wallpaperPlugin = "org.kde.image";
        ds[i].currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
        ds[i].writeConfig("Image", "file:///usr/share/vortex/escritorios/fondo-negro.jpg");
        ds[i].writeConfig("FillMode", "2");
    }
}
// Opaco (de color sólido) si esta versión de Plasma lo deja poner desde aquí.
function opaco(panel) {
    try { panel.opacity = "opaque"; } catch (e) {}
}
fondoVortex();
var barra = new Panel;
barra.location = "bottom";
barra.height = 48;
barra.hiding = "none";
barra.floating = false;
opaco(barra);

var izq = barra.addWidget("org.kde.plasma.panelspacer");
izq.currentConfigGroup = ["General"];
izq.writeConfig("expanding", "true");

var inicio = barra.addWidget("org.kde.plasma.kickoff");
inicio.currentConfigGroup = ["General"];
inicio.writeConfig("icon", "/usr/share/vortex/escritorios/inicio-windows.svg");
inicio.writeConfig("favoritesDisplay", "0");      // anclado en cuadrícula, como Windows 11
inicio.writeConfig("applicationsDisplay", "1");
inicio.writeConfig("primaryActions", "1");
inicio.writeConfig("showActionButtonCaptions", "false");
inicio.writeConfig("favorites", "applications:org.kde.dolphin.desktop,applications:kitty.desktop,applications:vortex-player.desktop,applications:vortexines-shop.desktop,applications:org.kde.konsole.desktop,applications:systemsettings.desktop");

var tareas = barra.addWidget("org.kde.plasma.icontasks");
tareas.currentConfigGroup = ["General"];
tareas.writeConfig("launchers", "applications:org.kde.dolphin.desktop,applications:kitty.desktop,applications:vortex-player.desktop,applications:vortexines-shop.desktop");
tareas.writeConfig("iconSpacing", "2");
tareas.writeConfig("indicateAudioStreams", "true");

var der = barra.addWidget("org.kde.plasma.panelspacer");
der.currentConfigGroup = ["General"];
der.writeConfig("expanding", "true");

barra.addWidget("org.kde.plasma.systemtray");
var reloj = barra.addWidget("org.kde.plasma.digitalclock");
reloj.currentConfigGroup = ["Appearance"];
reloj.writeConfig("showDate", "true");
reloj.writeConfig("dateDisplayFormat", "BelowTime");
reloj.writeConfig("dateFormat", "shortDate");
reloj.writeConfig("use24hFormat", "2");
barra.addWidget("org.kde.plasma.showdesktop");
