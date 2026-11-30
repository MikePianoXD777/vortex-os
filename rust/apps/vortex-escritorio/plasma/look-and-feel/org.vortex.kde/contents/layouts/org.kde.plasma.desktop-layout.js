// Vortexine's OS · KDE Plasma: el panel de fábrica de KDE Plasma (plantilla oficial).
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
loadTemplate("org.kde.plasma.desktop.defaultPanel");
fondoVortex();
// El panel de fábrica, pero opaco y con lanzadores que sí están instalados (el de fábrica ancla Discover,
// que Vortexine's OS no trae: salía con un «?»).
var ps = panels();
for (var i = 0; i < ps.length; i++) {
    opaco(ps[i]);
    var ws = ps[i].widgets("org.kde.plasma.icontasks");
    for (var j = 0; j < ws.length; j++) {
        ws[j].currentConfigGroup = ["General"];
        ws[j].writeConfig("launchers", "applications:systemsettings.desktop,preferred://filemanager,preferred://browser,applications:kitty.desktop,applications:vortex-player.desktop");
    }
}
