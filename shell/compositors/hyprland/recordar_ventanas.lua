-- Vortexine's OS: cada app abre en el monitor, y si la dejaste flotando con el tamaño, en que la cerraste.
--
-- Todo pasa dentro de Hyprland, sin procesos aparte: al cerrarse la última ventana de una app se anota dónde
-- estaba, y una regla de ventana la pone ahí antes de dibujarse (no hay saltos a la vista). La regla solo está
-- encendida mientras la app no tiene ninguna ventana abierta: así los diálogos, las ventanas emergentes y las
-- segundas ventanas salen como siempre. Juegos, pantalla completa y ventanas fijadas no se tocan.
--
-- Tus reglas ganan: hyprland.lua llama a iniciar() antes de poner cualquier otra, y en Hyprland manda la última.
-- Por eso también las apps que se cierren por primera vez usan una de las reglas apartadas aquí (redefinir una
-- regla por su nombre la deja en su sitio; una nueva quedaría detrás de las tuyas).

local M = {}

local TOPE = 100       -- apps recordadas (las que se cerraron hace más tiempo se olvidan)
local APARTADAS = 30   -- reglas libres para apps nuevas hasta el siguiente arranque
local VIDA_MINIMA = 5  -- segundos: lo que dura menos es una portada de arranque o un aviso
local ANCHO_MINIMO, ALTO_MINIMO = 200, 150 -- más chico que esto es una emergente
local NADA = "^$vortex-nada$" -- no coincide con ninguna ventana

-- El shell y sus piezas, diálogos del sistema y juegos.
local NUNCA = {
    "^$", "quickshell", "serpantinum", "^xdg%-desktop%-portal", "polkit", "^hyprpolkitagent$",
    "^hyprland%-share%-picker$", "^vortex%-miku$", "^vortex%-mascota$", "^pinentry", "^gcr%-prompter$",
    "zenity$", "^yad$", "kdialog$",
    "^steam_app_", "^steam_proton$", "^gamescope$", "%.exe$", "^minecraft", "sober$", "^waydroid", "mcpelauncher",
}

local function se_recuerda(clase)
    if type(clase) ~= "string" or #clase > 200 or clase:find("%c") then return false end
    local c = clase:lower()
    for _, patron in ipairs(NUNCA) do
        if c:find(patron) then return false end
    end
    return true
end

local function exacta(clase)
    return "^" .. clase:gsub("[%.%^%$%*%+%?%(%)%[%]%{%}%|\\]", "\\%0") .. "$"
end

local function leer(archivo)
    local apps = {}
    local f = io.open(archivo)
    if not f then return apps end
    for renglon in f:lines() do
        local clase, monitor, desc, flota, ancho, alto =
            renglon:match("^([^\t]+)\t([^\t]*)\t([^\t]*)\t([01])\t(%d+)\t(%d+)$")
        if clase and se_recuerda(clase) then
            apps[#apps + 1] = { clase = clase, monitor = monitor, desc = desc, flota = flota == "1",
                ancho = tonumber(ancho), alto = tonumber(alto) }
        end
    end
    f:close()
    return apps
end

local function escribir(archivo, apps)
    local tmp = archivo .. ".nuevo"
    local f = io.open(tmp, "w")
    if not f then return end
    for _, a in ipairs(apps) do
        f:write(a.clase, "\t", a.monitor, "\t", a.desc, "\t", a.flota and "1" or "0", "\t", a.ancho, "\t", a.alto, "\n")
    end
    f:close()
    os.rename(tmp, archivo)
end

-- El monitor guardado, si está conectado; «unset» (el de siempre) si no, o si solo hay uno.
local function monitor_de(a)
    local monitores = hl.get_monitors() or {}
    if #monitores < 2 or a.monitor == "" then return "unset" end
    local por_nombre, por_desc, iguales
    iguales = 0
    for _, m in ipairs(monitores) do
        local desc = (m.description or ""):gsub("%c", " ")
        if m.name == a.monitor and desc == a.desc then return m.name end
        if m.name == a.monitor then por_nombre = m.name end
        if a.desc ~= "" and desc == a.desc then
            por_desc, iguales = m.name, iguales + 1
        end
    end
    if iguales == 1 then return por_desc end -- el mismo monitor en otro puerto
    return a.desc == "" and por_nombre or "unset"
end

function M.iniciar(opciones)
    opciones = opciones or {}
    local ahora = opciones.ahora or os.time
    local home = os.getenv("HOME") or ""
    local estado = os.getenv("XDG_STATE_HOME")
    if not estado or estado == "" then estado = home .. "/.local/state" end
    local carpeta = opciones.carpeta or (estado .. "/vortex")
    local archivo = carpeta .. "/ventanas-recordadas"

    local apps = leer(archivo)
    local reglas = {}   -- clase → { nombre, regla, floto }
    local libres = {}   -- reglas apartadas sin app
    local abiertas = {} -- dirección → { clase, desde }
    local usadas = 0

    local function cuantas(clase)
        local n = 0
        for _, v in pairs(abiertas) do
            if v.clase == clase then n = n + 1 end
        end
        return n
    end

    local function apartar()
        usadas = usadas + 1
        local nombre = "vortex-recordar-" .. usadas
        return { nombre = nombre,
            regla = hl.window_rule({ name = nombre, enabled = false, match = { initial_class = NADA } }) }
    end

    local function poner(hueco, a)
        local regla = { name = hueco.nombre, enabled = cuantas(a.clase) == 0,
            match = { initial_class = exacta(a.clase) }, monitor = monitor_de(a) }
        if a.flota and a.ancho > 0 and a.alto > 0 then
            regla.float = true
            -- Si el monitor de ahora es más chico, cabe.
            regla.size = string.format("min(%d,monitor_w-20) min(%d,monitor_h-60)", a.ancho, a.alto)
            hueco.floto = true
        elseif hueco.floto then
            regla.float = false
        end
        hueco.regla = hl.window_rule(regla)
    end

    local function encender(clase, si)
        local hueco = reglas[clase]
        if hueco and hueco.regla and hueco.regla.set_enabled then hueco.regla:set_enabled(si) end
    end

    -- Al recargar la configuración ya hay ventanas abiertas.
    for _, w in ipairs(hl.get_windows and hl.get_windows() or {}) do
        if w.address and w.initial_class then abiertas[w.address] = { clase = w.initial_class } end
    end

    for _, a in ipairs(apps) do
        reglas[a.clase] = apartar()
        poner(reglas[a.clase], a)
    end
    for _ = 1, APARTADAS do libres[#libres + 1] = apartar() end

    local function anotar(w, clase)
        -- Pantalla completa, juegos y fijadas (imagen en imagen, minirreproductor): no dicen dónde va la app.
        if w.fullscreen == 2 or w.content_type == "game" or w.pinned then return end
        local monitor = w.monitor
        if not monitor then return end
        local nuevo = { clase = clase, monitor = monitor.name or "",
            desc = (monitor.description or ""):gsub("%c", " "), flota = w.floating and true or false,
            ancho = 0, alto = 0 }
        local previo
        for i, a in ipairs(apps) do
            if a.clase == clase then
                previo = table.remove(apps, i)
                break
            end
        end
        if w.fullscreen == 1 then
            -- Maximizada: se recuerda el monitor y queda el tamaño de antes.
            if previo then nuevo.flota, nuevo.ancho, nuevo.alto = previo.flota, previo.ancho, previo.alto end
        elseif nuevo.flota then
            local ancho, alto = math.floor(w.size.x), math.floor(w.size.y)
            if ancho < ANCHO_MINIMO or alto < ALTO_MINIMO then
                if previo then apps[#apps + 1] = previo end
                return
            end
            nuevo.ancho, nuevo.alto = ancho, alto
        end
        apps[#apps + 1] = nuevo
        while #apps > TOPE do table.remove(apps, 1) end
        escribir(archivo, apps)
        local hueco = reglas[clase] or table.remove(libres, 1)
        if hueco then
            reglas[clase] = hueco
            poner(hueco, nuevo)
        end
    end

    hl.on("window.open", function(w)
        if not (w and w.address and w.initial_class) then return end
        abiertas[w.address] = { clase = w.initial_class, desde = ahora() }
        encender(w.initial_class, false)
    end)

    hl.on("window.close", function(w)
        if not (w and w.address) then return end
        local antes = abiertas[w.address]
        abiertas[w.address] = nil
        local clase = antes and antes.clase or w.initial_class
        if not clase or cuantas(clase) > 0 then return end
        if se_recuerda(clase) and not (antes and antes.desde and ahora() - antes.desde < VIDA_MINIMA) then
            anotar(w, clase)
        end
        encender(clase, true)
    end)

    -- Un monitor que llega o se va cambia a dónde puede ir cada una.
    local function repasar()
        for _, a in ipairs(apps) do
            if reglas[a.clase] then poner(reglas[a.clase], a) end
        end
    end
    hl.on("monitor.added", repasar)
    hl.on("monitor.removed", repasar)

    -- Lo que sigue abierto al salir también se recuerda.
    hl.on("hyprland.shutdown", function()
        local vistas = {}
        local ventanas = hl.get_windows and hl.get_windows() or {}
        -- La usada más recientemente de cada app es la que manda.
        table.sort(ventanas, function(a, b) return (a.focus_history_id or 0) < (b.focus_history_id or 0) end)
        for _, w in ipairs(ventanas) do
            local clase = w.initial_class
            if clase and not vistas[clase] and se_recuerda(clase) then
                vistas[clase] = true
                anotar(w, clase)
            end
        end
    end)

    if not opciones.carpeta then
        local f = io.open(archivo, "a")
        if f then f:close() else hl.exec_cmd("mkdir -p \"$HOME/.local/state/vortex\"") end
    end
end

return M
