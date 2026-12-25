-- Prueba de config/hypr/hyprland.lua + atajos.lua fuera de Hyprland, con un «hl» falso que
-- anota lo que se registra. La corre pruebas/atajos.sh:  lua pruebas/atajos.lua RAIZ_DEL_REPO
--   1. ningún atajo queda registrado dos veces (cada pulsación haría dos cosas);
--   2. los atajos clave hacen lo que dice el README, y los de Serpantinum que chocaban se fueron;
--   3. la lógica de los atajos que son funciones: grupos de escritorios, escritorios especiales,
--      tamaños, imagen en imagen y reinicio del shell;
--   4. los comandos de shell de algunos atajos (Alt+Impr, Super+.), ejecutados de verdad con
--      programas falsos y un HOME temporal;
--   5. el respaldo de hyprland.lua cuando atajos.lua falta o falla: siguen los atajos de
--      Serpantinum y sale el aviso.
local RAIZ = arg[1] or "."

---------------------------------------------------------------------------------------------
-- hl falso
---------------------------------------------------------------------------------------------

local function describir(x)
    if type(x) == "function" then return "<función>" end
    if type(x) ~= "table" then return tostring(x) end
    if x.dsp then
        local partes = {}
        for _, a in ipairs(x.args) do partes[#partes + 1] = describir(a) end
        return x.dsp .. "(" .. table.concat(partes, ", ") .. ")"
    end
    local claves = {}
    for k in pairs(x) do claves[#claves + 1] = tostring(k) end
    table.sort(claves)
    local partes = {}
    for _, k in ipairs(claves) do
        local v = x[k]
        if v == nil then v = x[tonumber(k)] end
        partes[#partes + 1] = k .. "=" .. describir(v)
    end
    return "{" .. table.concat(partes, ", ") .. "}"
end

local function proxy(ruta)
    return setmetatable({}, {
        __index = function(_, k) return proxy(ruta == "" and k or (ruta .. "." .. k)) end,
        __call = function(_, ...) return { dsp = ruta, args = { ... } } end,
    })
end

local MODS = { super = "super", win = "super", windows = "super", mod4 = "super", meta = "super",
    ctrl = "ctrl", control = "ctrl", shift = "shift", alt = "alt", mod1 = "alt" }
local function normalizar(teclas)
    local partes = {}
    for parte in tostring(teclas):gmatch("[^+]+") do partes[#partes + 1] = (parte:gsub("%s+", "")):lower() end
    local tecla = table.remove(partes) or ""
    for i, m in ipairs(partes) do partes[i] = MODS[m] or m end
    table.sort(partes)
    return table.concat(partes, "+") .. "+" .. tecla
end

-- Lo que «ve» el escritorio falso (las pruebas lo cambian).
local estado = {
    escritorio = { id = 1 }, especial = nil, ventanas = {}, activa = nil,
    monitor = { width = 1920, height = 1080, scale = 1, x = 0, y = 0 },
}
local registro = { binds = {}, despachos = {}, eventos = {}, ejecutados = {}, avisos = {}, config = {}, reglas = {} }

local hl = { dsp = proxy("") }
function hl.bind(teclas, accion, opciones)
    local b = { teclas = teclas, accion = accion, opciones = opciones or {}, prendido = true }
    function b:set_enabled(si) if not self.terca then self.prendido = si end end
    function b:is_enabled() return self.prendido end
    function b:remove() self.quitado = true; self.prendido = false end
    registro.binds[#registro.binds + 1] = b
    return b
end
-- Relojes y teclas: la prueba los hace sonar y las aprieta.
local relojes, apretadas, animaciones = {}, {}, true
function hl.timer(funcion, opciones)
    local r = { funcion = funcion, ms = opciones.timeout, tipo = opciones.type, prendido = true }
    function r:set_enabled(si) self.prendido = si end
    relojes[#relojes + 1] = r
    return r
end
function hl.is_key_down(tecla) return apretadas[tecla] == true end
local capas = {}
function hl.get_layers() return capas end
function hl.get_config(clave) if clave == "animations.enabled" then return animaciones end end
function hl.dispatch(x) registro.despachos[#registro.despachos + 1] = x end
function hl.get_active_workspace() return estado.escritorio end
function hl.get_active_special_workspace() return estado.especial end
function hl.get_active_monitor() return estado.monitor end
function hl.get_active_window() return estado.activa end
function hl.get_windows() return estado.ventanas end
function hl.on(evento, cb)
    registro.eventos[evento] = registro.eventos[evento] or {}
    table.insert(registro.eventos[evento], cb)
end
function hl.config(valores) registro.config[#registro.config + 1] = valores end
function hl.window_rule(regla) registro.reglas[#registro.reglas + 1] = regla end
function hl.exec_cmd(comando) registro.ejecutados[#registro.ejecutados + 1] = comando end
hl.notification = { create = function(opciones) registro.avisos[#registro.avisos + 1] = opciones end }
setmetatable(hl, { __index = function() return function() end end }) -- hl.env, hl.window_rule...
_G.hl = hl

---------------------------------------------------------------------------------------------
-- Cargar la config del repo (con el shell del repo, no el de /usr/share)
---------------------------------------------------------------------------------------------

local PATH_ORIGINAL = package.path

-- Carga hyprland.lua del repo (con el shell del repo, no el de /usr/share). Estricto: si
-- atajos.lua falla, la prueba falla (hyprland.lua se lo tragaría y avisaría); con
-- estricto = false se carga tal cual, como en Hyprland. carpeta_atajos: de dónde sale atajos.lua.
-- carpeta_serp: de dónde sale Serpantinum (por defecto el del repo).
local function cargar_config(estricto, carpeta_atajos, carpeta_serp)
    for nombre in pairs(package.loaded) do
        if nombre == "atajos" or nombre:match("^config/") then package.loaded[nombre] = nil end
    end
    registro.binds, registro.despachos, registro.eventos, registro.ejecutados, registro.avisos = {}, {}, {}, {}, {}
    registro.config = {}
    registro.reglas = {}
    package.path = (carpeta_atajos and (carpeta_atajos .. "/?.lua;") or "") .. PATH_ORIGINAL
    local f = assert(io.open(RAIZ .. "/config/hypr/hyprland.lua"))
    local fuente = f:read("a")
    f:close()
    fuente = fuente:gsub('local serp = "[^"]*"', 'local serp = "' .. (carpeta_serp or (RAIZ .. "/shell/compositors/hyprland")) .. '"', 1)
    if estricto then
        fuente = fuente:gsub('pcall%(require, "atajos"%)', 'true, require("atajos")', 1)
        fuente = fuente:gsub('pcall%(atajos%.registrar%)', 'true, atajos.registrar()', 1)
    end
    assert(load(fuente, "@hyprland.lua"))()
end

cargar_config(true, RAIZ .. "/config/hypr")

local binds = {} -- clave normalizada → descripción
local veces = {}
local acciones = {}
for _, b in ipairs(registro.binds) do
    local clave = normalizar(b.teclas)
    veces[clave] = (veces[clave] or 0) + 1
    binds[clave] = describir(b.accion)
    acciones[clave] = b.accion
end

---------------------------------------------------------------------------------------------
-- Pruebas
---------------------------------------------------------------------------------------------

local fallos = 0
local function ok(nombre, cond, extra)
    if cond then
        print("  ok  " .. nombre)
    else
        print("  MAL " .. nombre .. (extra and ("  →  " .. tostring(extra)) or ""))
        fallos = fallos + 1
    end
end

print("== Atajos registrados: " .. #registro.binds)
local duplicados = {}
for clave, n in pairs(veces) do if n > 1 then duplicados[#duplicados + 1] = clave end end
table.sort(duplicados)
ok("ningún atajo duplicado", #duplicados == 0, table.concat(duplicados, ", "))
local restaurar_bloqueo = false
for _, valores in ipairs(registro.config) do
    if valores.misc and valores.misc.allow_session_lock_restore == true then restaurar_bloqueo = true end
end
ok("misc.allow_session_lock_restore activo (sin él Super+Alt+L no puede recuperar el bloqueo)", restaurar_bloqueo)

print("== Hoja de atajos (shell/src/assets/atajos.json, Super+F1)")
do
    local f = io.open(RAIZ .. "/shell/src/assets/atajos.json")
    ok("existe atajos.json", f ~= nil)
    if f then
        local hoja = f:read("a")
        f:close()
        local faltan, total = {}, 0
        -- Cada «"teclas": [...]» de la hoja: todas sus combinaciones tienen que estar registradas.
        for lista in hoja:gmatch('"teclas"%s*:%s*(%b[])') do
            for teclas in lista:gmatch('"([^"]+)"') do
                total = total + 1
                if not binds[normalizar(teclas)] then faltan[#faltan + 1] = teclas end
            end
        end
        ok("la hoja trae atajos (" .. total .. ")", total > 40)
        ok("cada atajo de la hoja existe", #faltan == 0, table.concat(faltan, ", "))
        ok("Super+F1 abre la hoja", (binds[normalizar("SUPER + F1")] or ""):find("serpantinum:toggle keybinds", 1, true) ~= nil,
            binds[normalizar("SUPER + F1")])
    end
end

print("== Qué hace cada atajo")
-- [atajo] = texto que debe aparecer en lo que hace
local esperado = {
    ["SUPER + SUPER_L"] = "toggle launcher", ["SUPER + Space"] = "toggle launcher",
    ["CTRL + ALT + Delete"] = "toggle system", ["SUPER + B"] = "toggle system",
    ["SUPER + N"] = "toggle notifications", ["SUPER + K"] = "toggle calendar",
    ["SUPER + V"] = "toggle clipboard", ["SUPER + ALT + V"] = "toggle clipboard",
    ["CTRL + ALT + V"] = "toggle volume", ["SUPER + H"] = "toggle guide",
    ["SUPER + SHIFT + N"] = "toggle network", ["SUPER + ALT + M"] = "toggle music",
    ["SUPER + SHIFT + W"] = "toggle wallpaper", ["SUPER + SHIFT + A"] = "toggle autohide",
    ["SUPER + A"] = "vortex claude", ["SUPER + G"] = "vortex modo-juego alternar",
    ["SUPER + O"] = "exec_cmd(vortex-miku)",
    ["SUPER + E"] = "thunar", ["SUPER + W"] = "firefox", ["SUPER + T"] = "kitty",
    ["SUPER + C"] = "zeditor", ["SUPER + L"] = "serpantinum lock",
    ["SUPER + F"] = "mode=fullscreen",
    ["SUPER + ALT + F"] = "mode=maximized", ["SUPER + ALT + Space"] = "window.float",
    ["CTRL + SUPER + Backslash"] = "window.center", ["SUPER + P"] = "window.pin", ["SUPER + Z"] = "window.drag", ["SUPER + X"] = "window.resize",
    ["SUPER + SHIFT + Left"] = "direction=left", 
    ["CTRL + SUPER + Left"] = "workspace=-1", ["CTRL + SUPER + Right"] = "workspace=+1",
    ["SUPER + Page_Up"] = "workspace=-1", ["SUPER + mouse_down"] = "workspace=+1",
    ["CTRL + SUPER + mouse_down"] = "workspace=+10",
    ["CTRL + SUPER + SHIFT + Right"] = "window.move({workspace=+1})",
    ["SUPER + ALT + S"] = "special:special", ["CTRL + SUPER + SHIFT + Down"] = "e+0",
    ["CTRL + ALT + TAB"] = "group.next", ["SUPER + Comma"] = "group.toggle",
    ["SUPER + U"] = "out_of_group", ["SUPER + SHIFT + Comma"] = "group.lock({action=toggle})",
    ["Print"] = "vortex-captura", ["SUPER + Print"] = "vortex-captura pantalla",
    ["ALT + Sys_Req"] = "vortex-captura ventana", ["SUPER + SHIFT + S"] = "vortex-captura",
    ["CTRL + ALT + R"] = "--record --full", ["SUPER + ALT + R"] = "--record --full",
    ["SUPER + SHIFT + ALT + R"] = "--backend wf-recorder", ["SUPER + SHIFT + C"] = "hyprpicker",
    ["CTRL + SUPER + Space"] = "playerctl play-pause", ["CTRL + SUPER + Equal"] = "playerctl next",
    ["CTRL + SUPER + Minus"] = "playerctl previous", ["CTRL + SUPER + Backspace"] = "playerctl stop",
    ["XF86AudioStop"] = "playerctl stop", ["SUPER + SHIFT + M"] = "mute-toggle",
    ["XF86AudioRaiseVolume"] = "10%+", ["XF86AudioLowerVolume"] = "10%-",
    ["XF86MonBrightnessUp"] = "brightness raise", ["XF86AudioMute"] = "mute-toggle",
    ["SUPER + SHIFT + L"] = "suspend-then-hibernate", ["CTRL + ALT + C"] = "clearNotifications",
    ["CTRL + SUPER + SHIFT + R"] = "serpantinum kill", 
    -- De Serpantinum, sin cambios (no chocan con nada de Caelestia).
    ["CTRL + SUPER + Up"] = "direction=u", ["CTRL + SUPER + Down"] = "direction=d",
}
local orden = {}
for k in pairs(esperado) do orden[#orden + 1] = k end
table.sort(orden)
for _, atajo in ipairs(orden) do
    local hace = binds[normalizar(atajo)]
    ok(atajo .. " → " .. esperado[atajo], hace and hace:find(esperado[atajo], 1, true), hace or "no está registrado")
end
-- Funciones: solo que existan.
for _, atajo in ipairs({ "SUPER + 1", "SUPER + 0", "SUPER + ALT + 5", "CTRL + SUPER + 2", "CTRL + SUPER + ALT + 3",
    "SUPER + S", "SUPER + M", "SUPER + D", "SUPER + R", "CTRL + SHIFT + Escape", "SUPER + Equal", "SUPER + ALT + Down",
    "SUPER + ALT + Backslash", "CTRL + SUPER + ALT + Backslash", "ALT + TAB", "SHIFT + ALT + TAB", "SUPER + TAB",
    "SUPER + Q", "SUPER + Left", "SUPER + RETURN",
    "CTRL + SUPER + ALT + R", "SUPER + ALT + L", "SUPER + Period", "SUPER + SHIFT + 3", "SUPER + SHIFT + 0" }) do
    ok(atajo .. " → función", type(acciones[normalizar(atajo)]) == "function")
end

-- Miku, el asistente de voz: el atajo y las reglas de su ventana (clase «vortex-miku»).
print("== Miku (Super+O y su ventana)")
do
    local miku
    for _, regla in ipairs(registro.reglas) do
        if regla.match and regla.match.class == "^vortex-miku$" then miku = regla end
    end
    ok("hay una regla de ventana para la clase vortex-miku", miku ~= nil)
    if miku then
        ok("flotante y fija en todos los escritorios", miku.float == true and miku.pin == true)
        ok("sin borde, sombra, blur ni esquinas redondeadas",
            miku.border_size == 0 and miku.no_shadow == true and miku.no_blur == true and miku.rounding == 0)
        ok("opaca al 100 % (gana a la regla de todas las ventanas al 95 %)", miku.opacity == "1.0 override")
        ok("no roba el teclado al abrirse, pero sí toma el foco al darle clic (escribir, botones)", miku.no_initial_focus == true and miku.no_focus == nil)
        ok("pegada al borde derecho, debajo de la barra (move = «monitor_w-window_w-N Y»; 7 de gaps_out y 41 = barra de 34 + 7)",
            type(miku.move) == "string" and miku.move:match("^monitor_w%-window_w%-%d+ %d+$") ~= nil, miku.move)
        ok("sin «size»: la app fija su tamaño (460x760 con el 3D, 420x240 sin él)", miku.size == nil)
    end
    -- Super+O estaba libre: si atajos.lua lo usara, saldría registrado dos veces y «ningún atajo
    -- duplicado» (arriba) fallaría. Si una actualización de Serpantinum lo estrenara, el filtro de
    -- «reemplazados» de hyprland.lua lo deja fuera: eso se prueba más abajo, con un Serpantinum que sí lo registra.
end

print("== Atajos de Serpantinum que ya no deben estar")
local fuera = {
    { "SUPER + F", "firefox" }, { "SUPER + R", "serpantinum reload" }, { "SUPER + SPACE", "playerctl" },
    { "SUPER + D", "toggle launcher" }, { "SUPER + C", "toggle clipboard" }, { "SUPER + S", "toggle calendar" },
    { "SUPER + M", "toggle music" }, { "SUPER + W", "toggle wallpaper" }, { "SUPER + V", "toggle volume" },
    { "SUPER + N", "toggle network" }, { "SUPER + SHIFT + Left", "resize" }, { "CTRL + SUPER + Left", "direction" },
}
for _, par in ipairs(fuera) do
    local hace = binds[normalizar(par[1])] or ""
    ok(par[1] .. " ya no es «" .. par[2] .. "»", not hace:find(par[2], 1, true), hace)
end
ok("los paneles de Serpantinum que no chocaban siguen (Super+B, Super+H)",
    binds[normalizar("SUPER + B")] and binds[normalizar("SUPER + H")])
-- (Serpantinum 2.5 ya no usa el evento «serpantinum:locks»: el aviso de Bloq Mayús / Bloq Num lo da serpantinum-core.)

---------------------------------------------------------------------------------------------
-- Lógica de las funciones
---------------------------------------------------------------------------------------------

local function pulsar(teclas)
    registro.despachos = {}
    local accion = acciones[normalizar(teclas)]
    assert(type(accion) == "function", teclas .. " no es una función")
    accion()
    local salida = {}
    for _, d in ipairs(registro.despachos) do salida[#salida + 1] = describir(d) end
    return table.concat(salida, " ; ")
end

print("== Escritorios (grupos de 10)")
estado.escritorio = { id = 1 }
ok("Super+3 desde el 1 va al 3 y cierra los paneles", pulsar("SUPER + 3") == "focus({workspace=3}) ; event(serpantinum:close)")
ok("Super+0 va al 10", pulsar("SUPER + 0"):find("workspace=10", 1, true))
estado.escritorio = { id = 12 }
ok("Super+3 desde el 12 va al 13", pulsar("SUPER + 3"):find("workspace=13", 1, true))
estado.escritorio = { id = 5 }
ok("Ctrl+Super+2 desde el 5 va al 15", pulsar("CTRL + SUPER + 2"):find("workspace=15", 1, true))
ok("Super+Alt+4 manda la ventana al 4", pulsar("SUPER + ALT + 4"):find("window.move({workspace=4})", 1, true))
estado.escritorio = { id = 10 }
ok("Super+3 desde el 10 (último del grupo 1) va al 3", pulsar("SUPER + 3"):find("workspace=3", 1, true))
ok("Ctrl+Super+1 desde el 10 se queda en el 10 (posición 10 del grupo 1)", pulsar("CTRL + SUPER + 1"):find("workspace=10", 1, true))
ok("Ctrl+Super+2 desde el 10 va al 20", pulsar("CTRL + SUPER + 2"):find("workspace=20", 1, true))
estado.escritorio = { id = 20 }
ok("Super+3 desde el 20 (último del grupo 2) va al 13", pulsar("SUPER + 3"):find("workspace=13", 1, true))
ok("Ctrl+Super+1 desde el 20 va al 10", pulsar("CTRL + SUPER + 1"):find("workspace=10", 1, true))
ok("Ctrl+Super+3 desde el 20 va al 30", pulsar("CTRL + SUPER + 3"):find("workspace=30", 1, true))
ok("Ctrl+Super+Alt+1 desde el 20 manda la ventana al 10", pulsar("CTRL + SUPER + ALT + 1"):find("window.move({workspace=10})", 1, true))
estado.escritorio = { id = 12 }
ok("Super+Shift+3 manda la ventana al 13 (por grupo, como Super+Alt+3)",
    pulsar("SUPER + SHIFT + 3") == "window.move({workspace=13}) ; event(serpantinum:close)")
estado.escritorio = { id = 1 }
ok("Super+Shift+0 desde el 1 manda la ventana al 10", pulsar("SUPER + SHIFT + 0"):find("window.move({workspace=10})", 1, true))
estado.escritorio = nil
ok("sin escritorio activo no falla", pulsar("SUPER + 1") == "")

print("== Vista (Alt+Tab y Super+Tab)")
do
    local vista = package.loaded["atajos"].vista
    -- Enfocar también sube la ventana: aquí se escribe «ir(X)».
    local function corto(t)
        return (t:gsub("focus%(%{window=address:(0x%w+)%}%) ; window%.alter_zorder%(%{mode=top, window=address:%1%}%)", "ir(%1)"))
    end
    local pulsar = function(teclas) return corto(pulsar(teclas)) end
    local function v(dir, uso, mas)
        local w = { address = dir, focus_history_id = uso, mapped = true, hidden = false, class = "kitty", title = dir }
        for k, x in pairs(mas or {}) do w[k] = x end
        return w
    end
    local function sonar(ms)
        local salida = {}
        registro.despachos = {}
        for _, r in ipairs(relojes) do
            if r.ms == ms and r.prendido then
                if r.tipo ~= "repeat" then r.prendido = false end
                r.funcion()
            end
        end
        for _, d in ipairs(registro.despachos) do salida[#salida + 1] = describir(d) end
        return corto(table.concat(salida, " ; "))
    end
    local function soltar() apretadas = {}; return pulsar("Alt_L") end
    local function tab() apretadas.Alt_L = true; return pulsar("ALT + TAB") end
    local vista_tecla = {}
    for _, k in ipairs({ "Escape", "Return", "Left", "Right", "Up", "Down" }) do
        vista_tecla["ALT + " .. k], vista_tecla["ALT + SHIFT + " .. k] = true, true
    end
    -- Ninguna tecla sola, nunca: Enter, Esc, las flechas y Backspace son de las apps.
    local solas = {}
    for _, b in ipairs(registro.binds) do
        local tecla = normalizar(b.teclas)
        if tecla:find("^%+") and not tecla:find("^%+xf86") and tecla ~= "+print" and not tecla:find("^%+alt_") then solas[#solas + 1] = b.teclas end
        if b.opciones.ignore_mods and not tecla:find("^%+alt_") then solas[#solas + 1] = b.teclas .. " (ignore_mods)" end
    end
    ok("ninguna tecla suelta (Enter, Esc, flechas…) está atada", #solas == 0, table.concat(solas, ", "))
    local function extras_prendidos()
        local n = 0
        for _, b in ipairs(registro.binds) do
            if vista_tecla[b.teclas] and b.prendido and not b.quitado then n = n + 1 end
        end
        return n
    end
    estado.ventanas = { v("0xc", 2), v("0xa", 0), v("0xb", 1), v("0xd", 3), v("0xe", -1),
        v("0xm", 4, { class = "vortex-miku" }), v("0xh", 5, { hidden = true }), v("0xg", 6, { hidden = true, group = {} }) }
    estado.activa = estado.ventanas[2]

    ok("un toque: con Tab todavía no pasa nada…", tab() == "")
    ok("…y al soltar Alt va a la anterior, sin avisarle al shell", soltar() == "ir(0xb)")
    ok("al terminar no queda ningún reloj prendido", sonar(60) .. sonar(400) .. sonar(150) == "")
    ok("soltar Alt sin haber pulsado Tab no hace nada", soltar() == "")

    tab()
    local s = sonar(60)
    ok("al mantener, el shell recibe la lista por uso, sin Miku ni las escondidas (las de un grupo sí)",
        s == "event(serpantinum:vista abrir 1 2 0xa,0xb,0xc,0xd,0xg,0xe)", s)
    vista.contesto()
    ok("si el shell contesta, no se cambia de ventana hasta soltar", sonar(400) == "")
    ok("otro Tab avanza y se dibuja", tab() == "event(serpantinum:vista paso 0xc)")
    apretadas.Shift_L = true
    ok("con Shift regresa, aunque Hyprland lo mande como ALT + TAB (grp:alt_shift_toggle)", tab() == "event(serpantinum:vista paso 0xb)")
    apretadas.Shift_L = nil
    ok("Esc y las flechas se prenden con la vista", extras_prendidos() == 12)
    ok("al soltar primero se enfoca y luego se avisa", soltar() == "ir(0xb) ; event(serpantinum:vista ir 0xb)")
    ok("Esc y las flechas quedan libres al cerrar", extras_prendidos() == 0)
    ok("…y si una se disparara sin la vista, la tecla le llega a la app", pulsar("ALT + Left") == "pass({window=activewindow})")

    tab(); sonar(60)
    ok("Esc deja todo como estaba", pulsar("ALT + Escape") == "event(serpantinum:vista cerrar)" and soltar() == "")

    tab(); sonar(60)
    ok("si el shell no contesta en 400 ms, se cambia de ventana en el momento", sonar(400) == "ir(0xb)")
    ok("…y cada Tab también", tab() == "ir(0xc)")
    ok("…y soltar no vuelve a enfocar", soltar() == "event(serpantinum:vista ir 0xc)")

    pulsar("SHIFT + ALT + TAB")
    ok("Shift+Alt+Tab empieza por la última", soltar() == "ir(0xe)")

    tab(); sonar(60); apretadas = {}
    ok("si «soltar Alt» se pierde, se nota y se va a la escogida", sonar(150):find("ir(0xb)", 1, true) ~= nil)

    tab(); sonar(60)
    local b = table.remove(estado.ventanas, 3)
    ok("si la escogida se cerró, va a la que sigue", soltar() == "ir(0xc) ; event(serpantinum:vista ir 0xc)")
    table.insert(estado.ventanas, 3, b)

    tab(); sonar(60); vista.elegir("0xd")
    ok("la que se escoge con las flechas es a la que se va", soltar():find("ir(0xd)", 1, true) ~= nil)
    tab(); sonar(60); registro.despachos = {}; vista.ir("0xg")
    ok("con un clic se va en el momento, y soltar Alt ya no hace nada",
        describir(registro.despachos[1]) == "focus({window=address:0xg})" and soltar() == "")

    estado.activa = nil
    tab()
    ok("en un escritorio vacío, el primero es la última que usaste", soltar() == "ir(0xa)")
    estado.ventanas = {}
    ok("sin ventanas no falla", tab() == "" and soltar() == "")

    for _, final in ipairs({ "soltar", "cancelar", "ir", "clasico", "perdida" }) do
        estado.ventanas = { v("0xa", 0), v("0xb", 1) }; estado.activa = estado.ventanas[1]
        tab(); sonar(60)
        if final == "soltar" then soltar() elseif final == "cancelar" then vista.cancelar() elseif final == "ir" then vista.ir("0xb")
        elseif final == "clasico" then vista.modo("clasico"); vista.modo("vista") else apretadas = {}; sonar(150) end
        ok("las teclas quedan libres al terminar así: " .. final, extras_prendidos() == 0)
        apretadas = {}; soltar()
    end
    -- Una que Hyprland no quiera apagar se quita, en vez de quedarse comiéndose la tecla.
    for _, b in ipairs(registro.binds) do if b.teclas == "ALT + Return" then b.terca = true end end
    tab(); soltar()
    ok("la que no se deja apagar se quita", extras_prendidos() == 0)
    estado.activa, estado.ventanas = nil, {}

    ok("Super+Enter abre la terminal y Super+flechas mueve el foco, como siempre", pulsar("SUPER + RETURN"):find("kitty", 1, true)
        and pulsar("SUPER + Left") == "focus({direction=left})" and pulsar("SUPER + Q") == "window.close()")
    capas = { { namespace = "qs-vista", keyboard_interactivity = 1 } }
    ok("con Super+Tab abierta son de la vista", pulsar("SUPER + RETURN") == "event(serpantinum:vista tecla enter)"
        and pulsar("SUPER + Left") == "event(serpantinum:vista tecla izquierda)" and pulsar("SUPER + Q") == "event(serpantinum:vista tecla cerrar)")
    capas = {}

    animaciones = false
    ok("Super+Tab le dice al shell si las animaciones están apagadas", pulsar("SUPER + TAB") == "event(serpantinum:vista alternar 0)")
    animaciones = true
    estado.activa = { class = "steam_app_570", fullscreen = 2 }
    ok("con un juego a pantalla completa, Super+Tab no le quita el teclado", pulsar("SUPER + TAB") == "")
    estado.activa = { class = "algo", fullscreen = 2, content_type = "game" }
    ok("…tampoco si la app dice que es un juego", pulsar("SUPER + TAB") == "")
    estado.activa = { class = "steam_app_570", fullscreen = 0 }
    ok("…pero en ventana sí se abre", pulsar("SUPER + TAB") ~= "")
    estado.activa = { class = "firefox", fullscreen = 2 }
    ok("…y sobre un video a pantalla completa también", pulsar("SUPER + TAB") ~= "")

    vista.modo("clasico")
    ok("«vortex alt-tab clasico»: como antes", tab() == "window.cycle_next()" and soltar() == "")
    apretadas = {}
    ok("…y con Shift al revés", pulsar("SHIFT + ALT + TAB") == "window.cycle_next({next=false})")
    vista.modo("vista")
    estado.activa, estado.ventanas = nil, {}
end

print("== Super+D (maximizar y volver al mosaico)")
estado.escritorio = { id = 1, has_fullscreen = false }
local s = pulsar("SUPER + D")
ok("sin maximizada, maximiza la activa (la del mouse)", s:find("mode=maximized", 1, true) and s:find("action=set", 1, true), s)
estado.escritorio = { id = 1, has_fullscreen = true, fullscreen_mode = 1, fullscreen_window = { address = "0xabc" } }
s = pulsar("SUPER + D")
ok("con una maximizada, la suelta aunque el foco esté en otra", s:find("action=unset", 1, true)
    and s:find("address:0xabc", 1, true) and s:find("mode=maximized", 1, true), s)
estado.escritorio.fullscreen_mode = 2
s = pulsar("SUPER + D")
ok("con una en pantalla completa (Super+F), también la suelta", s:find("action=unset", 1, true) and s:find("mode=fullscreen", 1, true), s)
estado.escritorio = nil
ok("sin escritorio activo no falla", pcall(pulsar, "SUPER + D"))

print("== Escritorios especiales")
estado.especial, estado.ventanas = nil, {}
ok("Super+S abre el especial genérico", pulsar("SUPER + S") == "workspace.toggle_special(special)")
estado.especial = { name = "special:music" }
ok("Super+S cierra el que esté abierto", pulsar("SUPER + S") == "workspace.toggle_special(music)")

estado.especial, estado.ventanas = nil, {}
s = pulsar("SUPER + M")
ok("Super+M va a special:music", s:find("focus({workspace=special:music})", 1, true), s)
ok("Super+M lanza Spotify (Flatpak) en ese escritorio", s:find("flatpak run com.spotify.Client", 1, true), s)
estado.ventanas = { { class = "Spotify", initial_title = "Spotify", title = "x", workspace = { name = "3" } } }
s = pulsar("SUPER + M")
ok("con Spotify en otro escritorio lo trae", s:find("window.move", 1, true) and s:find("workspace=special:music", 1, true), s)
ok("…y no abre otro", not s:find("exec_cmd", 1, true), s)
estado.ventanas = { { class = "Spotify", initial_title = "Spotify", title = "x", workspace = { name = "special:music" } } }
ok("con Spotify ya ahí no mueve ni lanza", pulsar("SUPER + M") == "focus({workspace=special:music})")
estado.especial = { name = "special:music" }
ok("estando abierto lo esconde", pulsar("SUPER + M") == "workspace.toggle_special(music)")
estado.especial, estado.ventanas = nil, {}
ok("Ctrl+Shift+Esc lanza Vortexine Task Manager", pulsar("CTRL + SHIFT + Escape"):find("'vortex-task-manager'", 1, true))
estado.especial, estado.ventanas = nil, {}
ok("Super+R lanza todoist", pulsar("SUPER + R"):find("'todoist'", 1, true))
estado.ventanas = { { class = "vortex-task-manager", title = "Vortexine Task Manager", workspace = { name = "special:sysmon" } } }
ok("con el Task Manager ya abierto no lanza otro", not pulsar("CTRL + SHIFT + Escape"):find("exec_cmd", 1, true))
estado.ventanas = { { class = "vortex-task-manager", title = "Vortexine Task Manager", workspace = { name = "3" } } }
ok("…y si está en otro escritorio lo trae", pulsar("CTRL + SHIFT + Escape"):find("window.move", 1, true))

print("== Ventanas")
estado.activa = { size = { x = 1000, y = 500 }, floating = false, address = "0xabc" }
ok("Super+= agranda el ancho 10 %", pulsar("SUPER + Equal") == "window.resize({relative=true, x=100.0, y=0.0})")
ok("Super+Shift+- achica el alto 10 %", pulsar("SUPER + SHIFT + Minus") == "window.resize({relative=true, x=0.0, y=-50.0})")
s = pulsar("SUPER + ALT + Backslash")
ok("imagen en imagen: flota, redimensiona, mueve y fija",
    s:find("^window.float%(%)") and s:find("window.resize", 1, true) and s:find("window.move", 1, true) and s:find("window.pin", 1, true), s)
s = pulsar("CTRL + SUPER + ALT + Backslash")
ok("tamaño normal: 55 × 70 % de la pantalla y centrar", s:find("x=1056", 1, true) and s:find("y=756", 1, true) and s:find("window.center", 1, true), s)
estado.monitor = { width = 1920, height = 1080, scale = 2, x = 0, y = 0 }
s = pulsar("CTRL + SUPER + ALT + Backslash")
ok("tamaño normal con escala 2: 55 × 70 % de la pantalla lógica (528 × 378)", s:find("x=528", 1, true) and s:find("y=378", 1, true), s)
estado.monitor = { width = 1920, height = 1080, scale = 1.5, x = 0, y = 0 }
s = pulsar("CTRL + SUPER + ALT + Backslash")
ok("tamaño normal con escala 1.5 (704 × 504)", s:find("x=704", 1, true) and s:find("y=504", 1, true), s)
estado.monitor = { width = 1920, height = 1080, x = 0, y = 0 }
s = pulsar("CTRL + SUPER + ALT + Backslash")
ok("tamaño normal sin escala informada se toma como 1", s:find("x=1056", 1, true) and s:find("y=756", 1, true), s)
estado.monitor = { width = 1920, height = 1080, scale = 1, x = 0, y = 0 }
estado.activa = nil
ok("sin ventana activa no fallan", pulsar("SUPER + Equal") == "no_op()" and pulsar("SUPER + ALT + Backslash") == "")

print("== Shell")
s = pulsar("CTRL + SUPER + ALT + R")
ok("Ctrl+Super+Alt+R mata el shell y lo arranca", s:find("serpantinum kill; sleep .1; ", 1, true) and s:find("serpantinumd start", 1, true), s)
ok("el reinicio lleva las reglas de logs de Qt", s:find("QT_LOGGING_RULES=", 1, true), s)
s = pulsar("SUPER + ALT + L")
ok("Super+Alt+L arranca el shell y bloquea", s:find("serpantinumd start", 1, true) and s:find("serpantinum lock", 1, true), s)

---------------------------------------------------------------------------------------------
-- Comandos de shell (se ejecutan de verdad, con programas falsos y un HOME temporal)
---------------------------------------------------------------------------------------------

local function mktemp()
    local p = assert(io.popen("mktemp -d"))
    local d = p:read("l")
    p:close()
    return d
end
local function escribir(ruta, texto)
    local f = assert(io.open(ruta, "w"))
    f:write(texto)
    f:close()
end
local function leer(ruta)
    local f = io.open(ruta)
    if not f then return "" end
    local t = f:read("a")
    f:close()
    return t
end
local TEMP = mktemp()
os.execute("mkdir -p '" .. TEMP .. "/bin' '" .. TEMP .. "/home'")
-- Un programa falso que anota cómo lo llamaron en TEMP/llamadas. «fallos»: las primeras N
-- veces sale con error (para probar los reintentos).
local function programa_falso(nombre, fallos_iniciales)
    escribir(TEMP .. "/bin/" .. nombre, string.format([[#!/bin/sh
echo "%s $*" >> "%s/llamadas"
n=$(cat "%s/cuenta-%s" 2>/dev/null || echo 0)
echo $((n + 1)) > "%s/cuenta-%s"
[ "$n" -ge %d ]
]], nombre, TEMP, TEMP, nombre, TEMP, nombre, fallos_iniciales or 0))
    os.execute("chmod +x '" .. TEMP .. "/bin/" .. nombre .. "'")
end
-- Corre un comando como lo haría Hyprland (sh -c) y devuelve las llamadas a programas falsos.
local function correr(comando)
    os.remove(TEMP .. "/llamadas")
    os.execute("rm -f '" .. TEMP .. "'/cuenta-*")
    escribir(TEMP .. "/comando.sh", comando)
    os.execute(string.format("env PATH='%s/bin':\"$PATH\" HOME='%s/home' XDG_CACHE_HOME='%s/home/.cache' sh '%s/comando.sh' >/dev/null 2>&1",
        TEMP, TEMP, TEMP, TEMP))
    return leer(TEMP .. "/llamadas")
end
local function comando_de_atajo(teclas)
    local accion = acciones[normalizar(teclas)]
    return accion and accion.args and accion.args[1]
end

print("== Alt+Impr (captura de la ventana activa)")
-- La lógica (sin ventana activa avisa y no captura) vive en bin/vortex-captura.
ok("Alt+Impr llama a vortex-captura ventana", comando_de_atajo("ALT + Sys_Req") == "vortex-captura ventana", comando_de_atajo("ALT + Sys_Req"))

print("== Super+. (selector de emojis)")
s = pulsar("SUPER + Period")
ok("Super+. escribe la pestaña 2 y abre el lanzador, en ese orden",
    s:match("^exec_cmd%(.*last_tab%.txt%) ; event%(serpantinum:toggle launcher%)$"), s)
ok("…en la carpeta de caché que vigila el lanzador", s:find("~/.cache/serpantinum/launcher/last_tab.txt", 1, true), s)
local escribe_pestana = registro.despachos[1] and registro.despachos[1].args[1]
correr(escribe_pestana or "false")
ok("el comando deja un 2 en last_tab.txt", leer(TEMP .. "/home/.cache/serpantinum/launcher/last_tab.txt") == "2\n",
    leer(TEMP .. "/home/.cache/serpantinum/launcher/last_tab.txt"))
-- Y funciona aunque la carpeta ya exista y tenga otra pestaña.
escribir(TEMP .. "/home/.cache/serpantinum/launcher/last_tab.txt", "0\n")
correr(escribe_pestana or "false")
ok("…también si ya había otra pestaña guardada", leer(TEMP .. "/home/.cache/serpantinum/launcher/last_tab.txt") == "2\n")

---------------------------------------------------------------------------------------------
-- Respaldo de hyprland.lua
---------------------------------------------------------------------------------------------

print("== Si atajos.lua falta o falla")
local function arrancar() -- lo que hace Hyprland al iniciar sesión
    for _, cb in ipairs(registro.eventos["hyprland.start"] or {}) do cb() end
end
local function comandos_con(texto)
    local halladas = {}
    for _, c in ipairs(registro.ejecutados) do if c:find(texto, 1, true) then halladas[#halladas + 1] = c end end
    return halladas
end
local function respaldo(titulo, carpeta, extra)
    local cargo, error_carga = pcall(cargar_config, false, carpeta)
    ok(titulo .. ": la config carga igual", cargo, error_carga)
    if not cargo then return end
    local nuevos = {}
    for _, b in ipairs(registro.binds) do nuevos[normalizar(b.teclas)] = describir(b.accion) end
    ok(titulo .. ": siguen los atajos de Serpantinum (Super+D abre el lanzador)",
        (nuevos[normalizar("SUPER + D")] or ""):find("toggle launcher", 1, true), nuevos[normalizar("SUPER + D")])
    ok(titulo .. ": siguen los de Vortex (Super+A habla con Claude)",
        (nuevos[normalizar("SUPER + A")] or ""):find("vortex claude", 1, true), nuevos[normalizar("SUPER + A")])
    ok(titulo .. ": no queda ningún atajo de Mike (Super+W sigue en los fondos)",
        (nuevos[normalizar("SUPER + W")] or ""):find("wallpaper", 1, true), nuevos[normalizar("SUPER + W")])
    arrancar()
    local aviso = registro.avisos[1]
    ok(titulo .. ": avisa con el aviso de Hyprland al iniciar", aviso and tostring(aviso.text):find("no se pudieron cargar los atajos", 1, true)
        and (aviso.timeout or 0) >= 5000, aviso and aviso.text)
    ok(titulo .. ": el aviso es de una sola línea y corto", aviso and not aviso.text:find("\n", 1, true) and #aviso.text < 400,
        aviso and #aviso.text)
    local envios = comandos_con("notify-send")
    ok(titulo .. ": también por notify-send, con reintentos (el shell tarda en tener servidor de notificaciones)",
        #envios == 1 and envios[1]:find("seq", 1, true) and envios[1]:find("sleep", 1, true), envios[1])
    if extra then extra(envios[1]) end
end

local vacia = TEMP .. "/sin-atajos"
os.execute("mkdir -p '" .. vacia .. "'")
respaldo("sin atajos.lua", vacia)

local rota = TEMP .. "/atajos-rota"
os.execute("mkdir -p '" .. rota .. "'")
escribir(rota .. "/atajos.lua", "esto no es lua (\n")
respaldo("atajos.lua con error de sintaxis", rota)

local falla = TEMP .. "/atajos-falla"
os.execute("mkdir -p '" .. falla .. "'")
escribir(falla .. "/atajos.lua", 'return { reemplaza = function() return false end, registrar = function() error("boom") end }\n')
respaldo("atajos.lua que falla al registrar", falla, function(comando)
    -- El comando de notify-send, ejecutado de verdad: reintenta hasta que funcione.
    programa_falso("notify-send", 2)
    local llamadas = correr(comando)
    local _, veces_notify = llamadas:gsub("notify%-send", "")
    ok("el aviso por notify-send reintenta hasta que hay servidor (falla 2 veces, sale a la 3.ª)", veces_notify == 3, llamadas)
    ok("…y el texto llega entero", llamadas:find("Vortex: atajos", 1, true) and llamadas:find("no se pudieron cargar los atajos", 1, true), llamadas)
end)

-- Un Serpantinum que estrena Super+O: Miku (Vortex) gana, y su atajo no sale dos veces.
print("== Un Serpantinum que estrena Super+O")
-- Copia de Serpantinum a cuyos atajos se les suma un Super+O.
local estreno = TEMP .. "/serp-estreno"
os.execute("mkdir -p '" .. estreno .. "' && cp -r '" .. RAIZ .. "/shell/compositors/hyprland/.' '" .. estreno .. "/'")
local keybinds = assert(io.open(estreno .. "/config/keybinds.lua", "a"))
keybinds:write('\nhl.bind("SUPER + O", hl.dsp.exec_cmd("serpantinum-estreno"))\n')
keybinds:close()
local estreno_ok, estreno_error = pcall(cargar_config, true, RAIZ .. "/config/hypr", estreno)
ok("la config carga con ese Serpantinum", estreno_ok, estreno_error)
if estreno_ok then
    local o = {}
    for _, b in ipairs(registro.binds) do
        if normalizar(b.teclas) == normalizar("SUPER + O") then o[#o + 1] = describir(b.accion) end
    end
    ok("Super+O queda registrado una sola vez", #o == 1, #o)
    ok("…y es el de Miku, no el de Serpantinum", o[1] and o[1]:find("vortex-miku", 1, true) and not o[1]:find("estreno", 1, true), o[1])
end

-- Con atajos.lua sano no hay ningún aviso.
local sana_ok, sana_error = pcall(cargar_config, true, RAIZ .. "/config/hypr")
ok("con atajos.lua sano la config carga", sana_ok, sana_error)
arrancar()
ok("…y no avisa de nada", #registro.avisos == 0 and #comandos_con("notify-send") == 0)

os.execute("rm -rf '" .. TEMP .. "'")

print()
if fallos > 0 then
    print(fallos .. " pruebas fallaron.")
    os.exit(1)
end
print("Todas las pruebas pasaron.")
