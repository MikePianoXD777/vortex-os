-- Prueba de shell/compositors/hyprland/recordar_ventanas.lua con un «hl» falso que aplica las reglas como
-- Hyprland: en el orden en que se pusieron por primera vez, redefinir por nombre no cambia el sitio, lo nuevo de
-- una regla se suma a lo viejo, y en cada efecto manda lo último.
--   lua pruebas/ventanas-recordadas.lua RAIZ_DEL_REPO CARPETA_TEMPORAL
local RAIZ, T = arg[1] or ".", arg[2]
package.path = RAIZ .. "/shell/compositors/hyprland/?.lua;" .. package.path
local modulo = require("recordar_ventanas")

local fallos = 0
local function probar(nombre, bien, detalle)
    if bien then
        print("  ok  " .. nombre)
    else
        fallos = fallos + 1
        print("  MAL " .. nombre .. (detalle and ("  → " .. tostring(detalle)) or ""))
    end
end

local reloj = 1000
local monitores, reglas, por_nombre, eventos, ventanas
local DP = { name = "DP-1", description = "Dell U2720Q 123" }
local HDMI = { name = "HDMI-A-1", description = "LG 24 456" }

-- Las reglas de la persona (hypr-mio.lua) se ponen después, con esta misma función.
local function window_rule(spec)
    local r = spec.name and por_nombre[spec.name]
    if not r then
        r = { efectos = {}, match = {} }
        reglas[#reglas + 1] = r
        if spec.name then por_nombre[spec.name] = r end
    end
    r.activa = spec.enabled ~= false
    for k, v in pairs(spec.match or {}) do r.match[k] = v end
    for k, v in pairs(spec) do
        if k ~= "name" and k ~= "match" and k ~= "enabled" then r.efectos[#r.efectos + 1] = { k, v } end
    end
    return { set_enabled = function(_, si) r.activa = si end }
end

-- Hyprland usa RE2; las reglas de aquí son «^literal$» con escapes, que se comparan quitándolos.
local function coincide(patron, clase)
    return patron:gsub("^%^", ""):gsub("%$$", ""):gsub("\\(.)", "%1") == clase
end

local function efectos(clase)
    local e = {}
    for _, r in ipairs(reglas) do
        if r.activa and r.match.initial_class and coincide(r.match.initial_class, clase) then
            for _, par in ipairs(r.efectos) do e[par[1]] = par[2] end
        end
    end
    return e
end

hl = {
    window_rule = window_rule,
    on = function(nombre, f) eventos[nombre] = f end,
    get_monitors = function() return monitores end,
    get_windows = function()
        local l = {}
        for _, w in pairs(ventanas) do l[#l + 1] = w end
        return l
    end,
    exec_cmd = function() end,
}

local function arrancar()
    reglas, por_nombre, eventos = {}, {}, {}
    modulo.iniciar({ carpeta = T, ahora = function() return reloj end })
end

local n = 0
local function abrir(clase, extra)
    n = n + 1
    local w = { address = "0x" .. n, initial_class = clase, floating = false, fullscreen = 0, monitor = DP,
        size = { x = 800, y = 600 }, content_type = "none" }
    for k, v in pairs(extra or {}) do w[k] = v end
    w.al_abrir = efectos(clase)
    ventanas[w.address] = w
    eventos["window.open"](w)
    return w
end
local function cerrar(w, segundos)
    reloj = reloj + (segundos or 60)
    eventos["window.close"](w)
    ventanas[w.address] = nil
end
local function archivo()
    local f = io.open(T .. "/ventanas-recordadas")
    if not f then return "" end
    local t = f:read("a")
    f:close()
    return t
end

monitores, ventanas = { DP, HDMI }, {}
arrancar()

local w = abrir("firefox")
probar("la primera vez no hay nada que aplicar", w.al_abrir.monitor == nil and w.al_abrir.size == nil)
w.monitor = HDMI
cerrar(w)
probar("al cerrar se anota", archivo() == "firefox\tHDMI-A-1\tLG 24 456\t0\t0\t0\n", archivo())
w = abrir("firefox")
probar("la siguiente va a ese monitor, sin forzar tamaño ni flotante",
    w.al_abrir.monitor == "HDMI-A-1" and w.al_abrir.float == nil and w.al_abrir.size == nil)

local segunda = abrir("firefox")
probar("una segunda ventana o un diálogo salen como siempre", segunda.al_abrir.monitor == nil)
segunda.monitor, segunda.floating, segunda.size = DP, true, { x = 400, y = 300 }
cerrar(segunda)
probar("cerrar un diálogo no cambia lo recordado", archivo():find("^firefox\tHDMI%-A%-1") ~= nil, archivo())
w.monitor, w.floating, w.size = DP, true, { x = 1000, y = 700 }
cerrar(w)
w = abrir("firefox")
probar("flotando: vuelve flotante y con su tamaño, ajustado si el monitor es más chico",
    w.al_abrir.monitor == "DP-1" and w.al_abrir.float == true
    and w.al_abrir.size == "min(1000,monitor_w-20) min(700,monitor_h-60)", w.al_abrir.size)
w.floating = false
cerrar(w)
w = abrir("firefox")
probar("si la volviste al mosaico, ya no flota", w.al_abrir.float == false)
cerrar(w)

-- Monitores
monitores = { DP, { name = "eDP-1", description = "panel" } }
eventos["monitor.removed"]()
w = abrir("kitty", { monitor = monitores[2] })
cerrar(w)
monitores = { DP, HDMI }
eventos["monitor.removed"]()
w = abrir("kitty")
probar("monitor desconectado: el de siempre", w.al_abrir.monitor == "unset", w.al_abrir.monitor)
cerrar(w, 1)
monitores = { DP, { name = "DP-3", description = "panel" } }
eventos["monitor.added"]()
w = abrir("kitty")
probar("el mismo monitor en otro puerto se reconoce", w.al_abrir.monitor == "DP-3", w.al_abrir.monitor)
cerrar(w, 1)
monitores = { DP }
eventos["monitor.removed"]()
w = abrir("firefox")
probar("con un solo monitor no se toca", w.al_abrir.monitor == "unset")
cerrar(w, 1)
monitores = { DP, HDMI }
eventos["monitor.added"]()

-- Lo que no se recuerda
local antes = archivo()
for _, c in ipairs({ "steam_app_570", "Minecraft* 1.21", "juego.exe", "xdg-desktop-portal-gtk", "org.quickshell",
    "zenity", "org.gnome.Zenity", "polkit-gnome-authentication-agent-1", "Waydroid", "" }) do
    cerrar(abrir(c))
end
cerrar(abrir("mpv", { fullscreen = 2 }))
cerrar(abrir("otro-juego", { content_type = "game" }))
cerrar(abrir("pip", { pinned = true }))
cerrar(abrir("portada"), 2)
cerrar(abrir("emergente", { floating = true, size = { x = 120, y = 90 } }))
probar("juegos, pantalla completa, diálogos del sistema, portadas y emergentes no se anotan", archivo() == antes,
    archivo())

-- Persistencia y reglas propias
arrancar()
window_rule({ match = { initial_class = "^kitty$" }, monitor = "DP-1" })
window_rule({ match = { initial_class = "^gimp$" }, float = false, monitor = "DP-1" })
w = abrir("kitty")
probar("sobrevive a reiniciar, y tu regla gana", w.al_abrir.monitor == "DP-1", w.al_abrir.monitor)
cerrar(w)
w = abrir("gimp", { floating = true, monitor = HDMI })
cerrar(w)
w = abrir("gimp")
probar("también gana en una app que se anota después de cargar tu regla",
    w.al_abrir.monitor == "DP-1" and w.al_abrir.float == false, w.al_abrir.monitor)
cerrar(w)

-- Recargar la configuración con ventanas abiertas (el modo juego recarga al salir)
w = abrir("firefox")
arrancar()
local otra = abrir("firefox")
probar("al recargar, lo abierto sigue contando", otra.al_abrir.monitor == nil, otra.al_abrir.monitor)
cerrar(otra)
cerrar(w)
probar("y al cerrar la última vuelve a aplicar", efectos("firefox").monitor ~= nil)

-- Al salir se anota lo que seguía abierto (manda la última usada de cada app)
abrir("thunar", { monitor = DP, focus_history_id = 3 })
abrir("thunar", { monitor = HDMI, focus_history_id = 1 })
eventos["hyprland.shutdown"]()
probar("al salir se anota lo que quedó abierto", archivo():find("thunar\tHDMI%-A%-1") ~= nil, archivo())
ventanas = {}

-- Un archivo roto no rompe nada
local f = assert(io.open(T .. "/ventanas-recordadas", "a"))
f:write("basura\n\0\0\0\nmedio\tDP-1\t\n")
f:close()
probar("un archivo con renglones rotos se lee igual", pcall(arrancar) and efectos("thunar").monitor == "HDMI-A-1")

-- Tope y caracteres raros en la clase
for i = 1, 130 do cerrar(abrir("app" .. i)) end
local renglones = select(2, archivo():gsub("\n", ""))
probar("se recuerdan 100 como mucho", renglones == 100, renglones)
cerrar(abrir("a+b (c).d"))
arrancar()
probar("una clase con signos de expresión regular coincide solo consigo misma",
    efectos("a+b (c).d").monitor == "DP-1" and efectos("aab c.d").monitor == nil)

os.exit(fallos == 0 and 0 or 1)
