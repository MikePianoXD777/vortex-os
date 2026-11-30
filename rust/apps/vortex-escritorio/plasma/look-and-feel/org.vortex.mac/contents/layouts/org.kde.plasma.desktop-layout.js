// Vortexine's OS · Mac: barra de menú arriba (logo, menú de la app, bandeja y reloj) y dock abajo.
// Como macOS (Apple), a la manera de WhiteSur (vinceliuice); en blanco y negro puro.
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
var menu = new Panel;
menu.location = "top";
menu.height = 28;
menu.hiding = "none";
menu.floating = false;
opaco(menu);

var logo = menu.addWidget("org.kde.plasma.kickoff");
logo.currentConfigGroup = ["General"];
logo.writeConfig("icon", "/usr/share/vortex/escritorios/logo-negro.svg");
logo.writeConfig("favorites", "applications:org.kde.dolphin.desktop,applications:kitty.desktop,applications:vortex-player.desktop,applications:vortexines-shop.desktop,applications:org.kde.konsole.desktop,applications:systemsettings.desktop");
menu.addWidget("org.kde.plasma.appmenu");
var hueco = menu.addWidget("org.kde.plasma.panelspacer");
hueco.currentConfigGroup = ["General"];
hueco.writeConfig("expanding", "true");
menu.addWidget("org.kde.plasma.systemtray");
var reloj = menu.addWidget("org.kde.plasma.digitalclock");
reloj.currentConfigGroup = ["Appearance"];
reloj.writeConfig("showDate", "true");
reloj.writeConfig("dateDisplayFormat", "BesideTime");
reloj.writeConfig("customDateFormat", "ddd d MMM");
reloj.writeConfig("dateFormat", "custom");
reloj.writeConfig("use24hFormat", "2");

var dock = new Panel;
dock.location = "bottom";
dock.height = 64;
dock.floating = true;
dock.hiding = "dodgewindows";
dock.alignment = "center";
try { dock.lengthMode = "fit"; } catch (e) {}
opaco(dock);
var apps = dock.addWidget("org.kde.plasma.icontasks");
apps.currentConfigGroup = ["General"];
apps.writeConfig("launchers", "applications:org.kde.dolphin.desktop,applications:kitty.desktop,applications:vortex-player.desktop,applications:vortexines-shop.desktop,applications:systemsettings.desktop");
apps.writeConfig("iconSpacing", "2");
apps.writeConfig("maxStripes", "1");
