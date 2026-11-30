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
