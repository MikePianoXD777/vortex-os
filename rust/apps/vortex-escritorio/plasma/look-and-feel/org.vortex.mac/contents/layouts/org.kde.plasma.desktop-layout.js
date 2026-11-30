// Vortexine's OS · Mac: barra de menú arriba (logo, menú de la app, bandeja y reloj) y dock abajo, de vidrio
// (liquid glass, tema de Plasma vortex-mac). Como macOS (Apple), a la manera de WhiteSur (vinceliuice).
// El fondo de Vortexine's OS en todos los escritorios.
function fondoVortex() {
    var ds = desktopsForActivity(currentActivity());
    for (var i = 0; i < ds.length; i++) {
        ds[i].wallpaperPlugin = "org.kde.image";
        ds[i].currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
        ds[i].writeConfig("Image", "file:///usr/share/vortex/escritorios/fondo-mac.jpg");
        ds[i].writeConfig("FillMode", "2");
    }
}
// De vidrio siempre (translúcido con desenfoque), aunque haya una ventana maximizada.
function vidrio(panel) {
    try { panel.opacity = "translucent"; } catch (e) {}
}
fondoVortex();
var menu = new Panel;
menu.location = "top";
menu.height = 28;
menu.hiding = "none";
menu.floating = false;
vidrio(menu);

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
dock.height = 62;
dock.floating = true;
dock.hiding = "none";
dock.alignment = "center";
try { dock.lengthMode = "fit"; } catch (e) {}
vidrio(dock);
// Solo apps que trae Vortexine's OS de fábrica (una que no esté sale con «?»).
var apps = dock.addWidget("org.kde.plasma.icontasks");
apps.currentConfigGroup = ["General"];
apps.writeConfig("launchers", "preferred://filemanager,preferred://browser,applications:vortex-player.desktop,applications:vortex-video.desktop,applications:vortex-connect.desktop,applications:vortexines-shop.desktop,applications:vortex-local-ai.desktop,applications:vortex-task-manager.desktop,applications:kitty.desktop,applications:systemsettings.desktop");
apps.writeConfig("iconSpacing", "1");
apps.writeConfig("maxStripes", "1");
apps.writeConfig("showOnlyCurrentDesktop", "false");
// Como en macOS: una rayita y la papelera al final.
dock.addWidget("org.kde.plasma.marginsseparator");
dock.addWidget("org.kde.plasma.trash");
