-- Vortexine's OS: config de Hyprland (~/.config/hypr/hyprland.lua).
-- Carga los módulos de Serpantinum desde el sistema (/usr/share/serpantinum), así sus
-- actualizaciones llegan solas, y encima pone lo de Vortex: los atajos de teclado
-- (atajos.lua, al lado de este archivo) y lo demás de este archivo. Tus cambios van en
-- ~/.config/vortex/hypr-mio.lua (se carga al final y gana sobre todo lo demás).
local home = os.getenv("HOME")
local serp = "/usr/share/serpantinum/compositors/hyprland"
package.path = serp .. "/?.lua;" .. package.path

-- Atajos de Serpantinum que Vortex usa para otra cosa (se dejan de registrar).
local reemplazados = {
    ["SUPER + A"] = true, -- autohide de la barra → Claude (va a SUPER + SHIFT + A)
    ["SUPER + E"] = true, -- nautilus
    ["SUPER + O"] = true, -- hoy libre en Serpantinum; si algún día lo usa, el atajo es de Miku (el asistente)
    ["SUPER + F1"] = true, -- hoy libre; es la hoja de atajos de Vortex (1.7.7)
    ["SUPER + SHIFT + T"] = true, -- hoy libre; copiar el texto de la pantalla (1.8)
    ["SUPER + SHIFT + G"] = true, -- hoy libre; la biblioteca de juegos (1.8)
    ["SUPER + SHIFT + R"] = true, -- hoy libre; reabrir la última app cerrada (4.5)
}

-- Atajos de teclado de Mike (los de su Caelestia, traducidos a Serpantinum). Si el archivo
-- falta o falla, el escritorio arranca igual con los atajos de Serpantinum y un aviso.
require("config/variables")
-- Aviso de que los atajos no cargaron. notify-send solo no basta: el servidor de notificaciones
-- es el propio shell, que arranca en este mismo evento, y si notify-send corre antes falla en
-- silencio. Por eso el aviso sale primero por Hyprland (no depende del shell) y después por
-- notify-send, que reintenta hasta que el shell esté arriba. Con un solo renglón del motivo: el
-- error de require lista todas las rutas probadas.
local function avisar_atajos(motivo)
    motivo = tostring(motivo):match("[^\n]*"):gsub("[^%w%s%.:/_%-]", ""):sub(1, 160)
    local texto = "Vortex: no se pudieron cargar los atajos de ~/.config/hypr/atajos.lua " ..
        "(prueba vortex configurar-usuario). " .. motivo
    hl.on("hyprland.start", function()
        pcall(function() hl.notification.create({ text = texto, timeout = 20000, color = "rgba(ff5555ff)" }) end)
        hl.exec_cmd("sh -c 'for i in $(seq 1 40); do notify-send -u critical \"Vortex: atajos\" \"" ..
            texto .. "\" && exit 0; sleep 1; done'")
    end)
end
local ok_atajos, atajos = pcall(require, "atajos")
-- Con un atajos.lua que no compila, require de Hyprland anota el error y devuelve algo vacío.
if not (ok_atajos and type(atajos) == "table" and atajos.reemplaza and atajos.registrar) then
    ok_atajos = false
    avisar_atajos(atajos)
    atajos = { reemplaza = function() return false end, registrar = function() end }
end

local bind_original = hl.bind
hl.bind = function(teclas, accion, opciones)
    if reemplazados[teclas] or atajos.reemplaza(teclas) then return end
    return bind_original(teclas, atajos.envolver and atajos.envolver(teclas, accion) or accion, opciones)
end

-- Comando que arranca el shell. Avisos del shell que no son errores: Qt avisa que la app ya
-- estaba registrada con el portal (el primer registro sí funcionó) y, sin adaptador
-- Bluetooth, que no existe org.bluez. Se silencian solo esas categorías y solo para el shell.
-- textinput: al cerrar un panel con un campo de texto, Qt avisa que desactiva la
-- entrada de texto de una superficie cuando el foco ya pasó a otra («disableSurface
-- … is focused»); es ruido del protocolo text-input-v3, la escritura funciona igual.
local function comando_shell()
    -- io.socket: Hyprland contesta y cuelga, y Quickshell lo anota como error cada vez que se abre la vista.
    local reglas = "qt.qpa.services.warning=false;qt.qpa.wayland.textinput.warning=false;quickshell.io.socket.warning=false"
    local bt = io.open("/sys/class/bluetooth/hci0/address")
    if bt then bt:close() else reglas = reglas .. ";quickshell.dbus.objectmanager.warning=false" end
    -- Vortex 1.7.5: quickshell usa jemalloc, que guardaba la memoria que el shell soltaba (al cerrar un
    -- panel) en vez de devolverla; así la devuelve al segundo. (MALLOC_ARENA_MAX/MALLOC_TRIM_* son de
    -- glibc y aquí no hacen nada.)
    -- 2.9.1: Qt ya no despierta los portales al arrancar el shell (siguen levantándose cuando una app los
    -- pide). Solo aquí: las apps no lo heredan.
    -- 4.0: narenas:2. jemalloc hacía 4 arenas por núcleo (64 en un i7 de 16 hilos) y cada una guarda sus
    -- bloques a medio llenar; con el caché por hilo, 2 arenas no agregan esperas.
    local memoria = "MALLOC_CONF='background_thread:true,dirty_decay_ms:1000,muzzy_decay_ms:0,narenas:2'"
        .. " QT_NO_XDG_DESKTOP_PORTAL=1"
    -- 3.5.2: con NVIDIA, el driver pierde un poco de memoria por cada cuadro que el shell presenta con
    -- «explicit sync» (libnvidia-eglcore; ~1 KB por cuadro): con el fondo animado y el visualizador
    -- eran 2-10 MB por minuto que no se devolvían nunca (2,3 GB en 5 h). Con la sincronización
    -- implícita no pasa. Solo para el shell: los juegos y las apps no lo heredan.
    local nv = io.open("/proc/driver/nvidia/version")
    if nv then
        nv:close()
        memoria = memoria .. " __NV_DISABLE_EXPLICIT_SYNC=1"
    end
    -- 3.3: en el perfil bajo el shell dibuja a 60 Hz en un solo hilo: cuesta menos memoria que «threaded».
    local f_bajo = io.open(os.getenv("HOME") .. "/.config/vortex/rendimiento")
    if f_bajo then
        if f_bajo:read("l") == "bajo" then
            memoria = memoria .. " QSG_RENDER_LOOP=basic env -u QSG_USE_SIMPLE_ANIMATION_DRIVER"
        end
        f_bajo:close()
    end
    return "QT_LOGGING_RULES='" .. reglas .. "' " .. memoria .. " serpantinumd start"
end
if ok_atajos then atajos.comando_shell = comando_shell end

-- Serpantinum 2.5 fija QT_QPA_PLATFORMTHEME=qt6ct para todas las apps Qt; Vortex no instala qt6ct (los
-- iconos del shell salen de QS_ICON_THEME, más abajo), así que esa variable se deja como esté.
local env_original = hl.env
hl.env = function(nombre, valor)
    if nombre == "QT_QPA_PLATFORMTHEME" then return end
    return env_original(nombre, valor)
end
require("config/env")
hl.env = env_original
-- No se carga config/autostart: activa EasyEffects en cada inicio de sesión.
hl.on("hyprland.start", function()
    -- 4.0: el texto lo guarda en cliphist vortex-enlace (un solo escucha de texto); si falta, el de siempre.
    hl.exec_cmd("command -v vortex-enlace >/dev/null || exec wl-paste --type text --watch cliphist store")
    hl.exec_cmd("wl-paste --type image --watch cliphist store")
    hl.exec_cmd(comando_shell())
    -- Primer inicio: pone el primer fondo de Vortex si todavía no hay ninguno.
    hl.exec_cmd("vortex primer-inicio")
    -- Vortex 1.8: memorias USB y tarjetas SD: las monta y avisa con «Abrir» y «Expulsar» (bin/vortex-usb).
    hl.exec_cmd("vortex-usb")
    -- Vortex 2.5: copias el enlace de un video (YouTube, TikTok, Instagram, X) y ofrece bajarlo (bin/vortex-enlace).
    hl.exec_cmd("vortex-enlace")
    -- Vortex 2.5: «Hacer PDF» en el clic derecho de Thunar sobre fotos (bin/vortex-pdf); si ya está, no hace nada.
    hl.exec_cmd("vortex-pdf accion")
    -- Vortex 2.7: «Pasar al cel» en el clic derecho de Thunar (bin/vortex-qr) y, si actualizaste mientras
    -- jugabas, las novedades que quedaron sin ver.
    hl.exec_cmd("vortex-qr accion")
    hl.exec_cmd("vortex novedades mostrar")
    -- Vortex 1.8: fondos que cambian solos (si se encendió en Ajustes → Tema; si no, solo duerme).
    hl.exec_cmd("vortex fondos-auto correr")
    -- Vortex 4.1: la compañera de escritorio, si la encendiste («vortex mascota on»); si no, nada.
    hl.exec_cmd("vortex mascota al-iniciar")
    -- Gestor de recursos automático (prioridad a la ventana enfocada, modo juego solo y
    -- presión de memoria). «vortex gestor apagar» lo deshabilita.
    hl.exec_cmd("systemctl --user -q is-enabled vortex-gestor.service && systemctl --user start vortex-gestor.service")
    -- Solo en el live (/etc/vortex/live): que el teclado del escritorio siga al que se elige en la
    -- página «Teclado» de Calamares, que en Wayland solo se lo dice a localed. Escucha a D-Bus,
    -- no gasta CPU; en el sistema instalado la marca ya no existe y esto no hace nada.
    local live = io.open("/etc/vortex/live")
    if live then
        live:close()
        hl.exec_cmd("vortex-teclado-live")
    end
end)
-- Escala de los monitores: la de Serpantinum (1.0). No se pone scale = "auto" porque Hyprland lo
-- calcula solo con los píxeles por pulgada y cambiaría pantallas de 1080p: 1.5 desde 140 PPI (una
-- laptop de 15.6" o menos) y 2 si la pantalla no informa su tamaño (p. ej. algunas VMs). Quien tenga una
-- pantalla 2.8K/4K lo pone en ~/.config/vortex/hypr-mio.lua:
--   hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })
require("config/monitors")
-- Cada pantalla a su frecuencia más alta (hasta 240 Hz) en su resolución máxima: «preferred» deja
-- muchos monitores de 144-240 Hz en 60. Lo hace bin/vortex-pantallas al entrar, al conectar un
-- monitor y al recargar la config (cada recarga vuelve a aplicar config/monitors con «preferred» y
-- dejaba la pantalla en 60 Hz, p. ej. después de «vortex actualizar»); no toca los que configuraste
-- en hypr-mio.lua o en Ajustes → Pantalla. No usamos «highrr»: puede bajar la resolución con tal de
-- subir los Hz; vortex-pantallas se queda en la nativa.
hl.on("hyprland.start", function() hl.exec_cmd("vortex-pantallas") end)
hl.on("monitor.added", function() hl.exec_cmd("vortex-pantallas") end)
hl.on("config.reloaded", function() hl.exec_cmd("vortex-pantallas") end)
require("config/settings")
-- Vortexine's 1.2: ventanas más redondeadas, con curva suave (como el shell, borderRadius 18), y
-- un 15 % más de espacio entre ventanas y en las orillas (4 → 5 y 6 → 7 px).
hl.config({
    decoration = { rounding = 18, rounding_power = 2.5 },
    general = { gaps_in = 5, gaps_out = 7 },
})
require("config/keybinds")
hl.bind = bind_original

-- Cada app abre en el monitor (y flotando, con el tamaño) en que la cerraste; el módulo viene con el shell.
-- Va antes de cualquier otra regla de ventana: la última manda, así las de Vortex y las tuyas ganan.
pcall(function() require("recordar_ventanas").iniciar() end)

-- Iconos de las apps Qt del shell sin forzar un tema Qt a todo el sistema.
hl.env("QS_ICON_THEME", "Adwaita")
-- Vortex 2.8.2: menús y apps Qt a la frecuencia real del monitor. De fábrica, Qt avanza las animaciones
-- a ~60 cuadros aunque la pantalla vaya a 200 Hz (medido: 60; con estas dos, 200 en el de 200 Hz y 60 en
-- el de 60 Hz). Cuesta unos 47 MB más en el shell, porque cada ventana vuelve a dibujar en su propio hilo
-- (por eso la 2.6 usaba QSG_RENDER_LOOP=basic, que se queda en 63). Vulkan no: gasta mucha más memoria.
hl.env("QSG_RENDER_LOOP", "threaded")
hl.env("QSG_USE_SIMPLE_ANIMATION_DRIVER", "1")

hl.config({
    ecosystem = { no_update_news = true, no_donation_nag = true },
    -- Los juegos con la regla «immediate» pueden ir sin vsync (menos latencia).
    general = { allow_tearing = true },
    -- allow_session_lock_restore: sin esto Hyprland rechaza el bloqueo nuevo si el shell murió con
    -- la pantalla bloqueada y Super+Alt+L (recuperar el bloqueo) no puede hacer nada.
    -- background_color: 4.0, negro mientras el shell arranca (antes se veía un gris de Hyprland un segundo).
    -- key_press/mouse_move_enables_dpms: la pantalla la apaga y la prende el shell; si el shell se cae con la
    -- pantalla apagada, sin esto se quedaba en negro aunque se tocara el teclado.
    misc = { font_family = "Sans", allow_session_lock_restore = true, background_color = 0x000000,
        key_press_enables_dpms = true, mouse_move_enables_dpms = true },
})

-- Teclado del sistema (lo guarda el instalador; Serpantinum fija «us»).
local ok, teclado = pcall(dofile, home .. "/.config/vortex/teclado.lua")
if ok and type(teclado) == "string" then
    hl.config({ input = { kb_layout = teclado } })
elseif ok and type(teclado) == "table" then
    hl.config({ input = { kb_layout = teclado.layout, kb_variant = teclado.variant or "" } })
end

-- Vortex 2.8.5: en laptops, cursor dibujado por software. Con el automático, en algunas (sobre todo con
-- dos gráficas) el cursor por hardware no se dibuja: existe y responde, pero no se ve.
-- Vortex 3.5.2: lo mismo con cualquier gráfica AMD (fabricante 0x1002), también en PCs de escritorio:
-- un usuario con AMD reportó (TikTok, 17/11/2026) que el mouse no se veía.
local function cursor_por_software()
    for _, bateria in ipairs({ "BAT0", "BAT1", "BAT2", "BATT", "BATC", "CMB0" }) do
        local f = io.open("/sys/class/power_supply/" .. bateria .. "/type")
        if f then
            f:close()
            return true
        end
    end
    for i = 0, 9 do
        local f = io.open("/sys/class/drm/card" .. i .. "/device/vendor")
        if f then
            local fabricante = f:read("*l")
            f:close()
            if fabricante == "0x1002" then return true end
        end
    end
    return false
end
if cursor_por_software() then
    hl.config({ cursor = { no_hardware_cursors = 1 } })
end

-- Juegos de Steam, Lutris y gamescope: sin vsync y sin que se bloquee la pantalla.
-- Ventanas como en Caelestia: un poco transparentes (95 %) con el fondo desenfocado detrás, menos
-- en pantalla completa y en los juegos (ahí, opacas). El modo juego apaga el desenfoque.
-- 4.0 (diseño nuevo, tema Obsidian de fábrica): todo sólido. Ventanas opacas, sin sombra, con un
-- borde blanco fino en la activa, esquinas de 20 y más aire entre ventanas (como las islas de la barra,
-- que flotan a 10 px). Si en Ajustes prendes el desenfoque o el liquid glass (theme.blurBackground), o
-- usas otro tema, vuelve lo de antes: 95 % con el fondo desenfocado detrás.
local diseno_solido = false
do
    local f = io.open((os.getenv("XDG_CONFIG_HOME") or (home .. "/.config")) .. "/serpantinum/settings.json")
    local ajustes = f and f:read("a") or ""
    if f then f:close() end
    diseno_solido = ajustes:find('"activePreset"%s*:%s*"Obsidian"') ~= nil
        and ajustes:find('"blurBackground"%s*:%s*true') == nil
end
hl.config({ decoration = { blur = { ignore_opacity = true, popups = true, input_methods = true } } })
if diseno_solido then
    hl.config({
        general = {
            gaps_in = 6, gaps_out = 12, border_size = 1,
            col = { active_border = "rgba(ffffffd9)", inactive_border = "rgba(2a2a2aff)" },
        },
        -- Sin desenfoque: en el diseño sólido nada lo usa, y Hyprland igual guardaba el fondo desenfocado
        -- (~8 MB y trabajo de GPU). Si la persona prende desenfoque o liquid glass, diseno_solido es falso.
        decoration = { rounding = 20, shadow = { enabled = false }, blur = { enabled = false } },
    })
else
    hl.window_rule({ match = { fullscreen = false }, opacity = "0.95 override" })
end
hl.window_rule({ match = { class = "^(steam_app_.*|gamescope)$" }, opacity = "1.0 override" })
hl.window_rule({ match = { class = "^(steam_app_.*|gamescope)$" }, immediate = true, idle_inhibit = "always" })
-- Los demás juegos, solo en pantalla completa: con control no hay teclado ni mouse que avise que estás ahí,
-- y la pantalla se bloqueaba a media partida (Wine y Lutris, Roblox, Minecraft, emuladores de Android).
hl.window_rule({
    match = { class = "^(.+\\.exe|org\\.vinegarhq\\.Sober|sober|Minecraft.*|io\\.mrarm\\.mcpelauncher.*|mcpelauncher.*)$" },
    idle_inhibit = "fullscreen",
})

-- Miku, el asistente de voz (vortex-miku, app de Qt con app_id «vortex-miku»): una ventana
-- flotante sin marco que el atajo abre y cierra. Wayland no deja que la app se coloque ni se
-- ponga encima, así que eso lo hacen estas reglas: fija en todos los escritorios (pin), sin
-- borde, sombra, blur ni animación (el fondo de la ventana es transparente: el contorno del
-- personaje no debe llevar nada alrededor), opaca al 100 % (si no, la regla de arriba de «todas
-- las ventanas al 95 %» la volvería un poco transparente), sin quitarte el teclado al abrirse (al
-- darle clic sí lo toma, para que puedas escribirle y usar sus botones), y pegada al borde derecho
-- justo debajo de la barra, a la misma distancia que cualquier ventana (gaps_out = 7). La barra mide 34 px (40 al 85 % del shell de la 1.2), así que
-- la ventana arranca en 34 + 7 = 41. El redondeo lo dibuja la app (18, como todo lo demás): aquí
-- 0, para que Hyprland no recorte el contorno del personaje. No lleva «size»: la app fija su
-- tamaño (460x760 con el 3D, 420x240 sin él) y lo cambia al reabrirse. Si cambias el tamaño del
-- shell (general.uiScale) o el alto de la barra, cambia el segundo número de «move» (o muévela a
-- mano: hyprctl dispatch movewindowpixel).
hl.window_rule({
    name = "vortex-miku",
    match = { class = "^vortex-miku$" },
    float = true,
    pin = true,
    no_initial_focus = true,
    no_shadow = true,
    no_blur = true,
    no_dim = true,
    no_anim = true,
    opacity = "1.0 override",
    border_size = 0,
    rounding = 0,
    move = "monitor_w-window_w-7 41",
})

-- Juegos de Android (4.0, bin/vortex-android): la ventana de Android completo sale maximizada, opaca y
-- sin que la pantalla se apague mientras juegas en pantalla completa.
hl.window_rule({
    name = "vortex-android",
    match = { class = "^(Waydroid|waydroid\\..*)$" },   -- con una app al frente se llama waydroid.<paquete>
    maximize = true,
    opacity = "1.0 override",
    idle_inhibit = "fullscreen",
})

-- Vortex App Installer (1.10): sale flotando al centro, como un diálogo, aunque estés en mosaico (abre
-- lo que descargas y lo instala o descomprime). Su tamaño es el de la app.
hl.window_rule({
    name = "vortex-app-installer",
    match = { class = "^vortex-app-installer$" },
    float = true,
    center = true,
    size = "760 720",
})

-- Mini reproductor de Vortex Player (2.4, Ctrl+M): flotando, en todos los escritorios y abajo a la derecha,
-- encima de todo. Se reconoce por su título (es otra ventana de la misma app).
hl.window_rule({
    name = "vortex-player-mini",
    match = { title = "^Vortex Player · Mini$" },
    float = true,
    pin = true,
    opacity = "1.0 override",
    move = "monitor_w-window_w-20 monitor_h-window_h-20",
})

-- La imagen en imagen de Vortex Web (Alt+P o el botón sobre el video): flotante, fija encima de todo y
-- abajo a la derecha. También por título.
hl.window_rule({
    name = "vortex-web-pip",
    match = { title = "^Vortex Web · Imagen en imagen$" },
    float = true,
    pin = true,
    size = "480 270",
    -- No le quita el teclado a lo que estabas haciendo.
    no_initial_focus = true,
    opacity = "1.0 override",
    move = "monitor_w-window_w-20 monitor_h-window_h-20",
})

-- La vista de ventanas (Alt+Tab y Super+Tab) trae su propia animación: cada ventana sale de su lugar real. Con
-- la de Hyprland encima (medio segundo apareciendo) se veían dos veces.
hl.layer_rule({ name = "vortex-vista", match = { namespace = "^qs-vista$" }, no_anim = true })

-- Gestor de ventanas (1.7.5, Ajustes → Pantalla o «vortex ventanas mosaico|kde»). De fábrica, mosaico
-- (como qtile). En «kde», para quien viene de KDE o Windows: cada ventana se abre flotante y encimada, se
-- arrastra de su barra de título (minimizar, maximizar y cerrar), se pega a las orillas y a las otras
-- ventanas, y el teclado sigue al clic, no al mouse. La barra es el plugin hyprbars, que «vortex ventanas
-- kde» compila para tu Hyprland; si falta o no carga, las ventanas flotan igual, sin barra.
local f_ventanas = io.open(home .. "/.config/vortex/ventanas")
local modo_ventanas = f_ventanas and f_ventanas:read("l") or "mosaico"
if f_ventanas then f_ventanas:close() end
-- Con un Hyprland sin plugins por Lua (o el falso de las pruebas) no hay barra, sin romper la config.
local plugins = type(hl.plugin) == "table" and hl.plugin or {}
local version = type(hl.version) == "function" and hl.version() or nil
local barras = version and (home .. "/.local/share/vortex/hyprbars/hyprbars-" .. version .. ".so")
if modo_ventanas == "kde" then
    hl.window_rule({ name = "vortex-kde", match = { class = ".*" }, float = true })
    hl.config({
        general = { snap = { enabled = true, respect_gaps = true }, resize_on_border = true },
        input = { follow_mouse = 2 },
    })
    local f_barras = barras and plugins.load and io.open(barras)
    if f_barras then
        f_barras:close()
        pcall(plugins.load, barras)
    end
    if plugins.hyprbars then
        -- Los botones corren un comando; antes de correrlo, hyprbars le da el foco a su ventana.
        local function orden(lua) return "hyprctl dispatch '" .. lua .. "'" end
        local maximizar = orden('hl.dsp.window.fullscreen({ mode = "maximized" })')
        hl.config({ plugin = { hyprbars = {
            enabled = true,
            bar_height = 30,
            bar_color = "rgba(1e1e2ef2)",
            col = { text = "rgb(cdd6f4)" },
            bar_text_font = "Sans",
            bar_text_size = 11,
            bar_text_weight = "medium",
            bar_part_of_window = true,
            bar_precedence_over_border = true,
            bar_padding = 10,
            bar_button_padding = 8,
            on_double_click = maximizar,
        } } })
        -- De derecha a izquierda: cerrar, maximizar y minimizar (manda la ventana a un escritorio
        -- escondido; vuelve al picarle en la barra o en el dock, ver abajo).
        plugins.hyprbars.add_button({ bg_color = "rgb(f38ba8)", fg_color = "rgb(1e1e2e)", size = 16, icon = "✕",
            action = orden("hl.dsp.window.close()") })
        plugins.hyprbars.add_button({ bg_color = "rgb(45475a)", fg_color = "rgb(cdd6f4)", size = 16, icon = "□",
            action = maximizar })
        plugins.hyprbars.add_button({ bg_color = "rgb(45475a)", fg_color = "rgb(cdd6f4)", size = 16, icon = "–",
            action = orden('hl.dsp.window.move({ workspace = "special:minimizadas", follow = false })') })
        -- Miku no lleva barra: es una ventana sin marco.
        hl.window_rule({ name = "vortex-kde-miku", match = { class = "^vortex-miku$" }, ["hyprbars:no_bar"] = true })
    end
    -- Una ventana minimizada que recibe el foco (la barra y el dock enfocan la ventana) vuelve al
    -- escritorio en el que estás, en vez de quedarse en el escondido.
    hl.on("window.active", function(ventana)
        local escritorio = ventana and ventana.workspace
        if not (escritorio and escritorio.name == "special:minimizadas") then return end
        local destino = hl.get_active_workspace()
        if not destino then return end
        hl.dispatch(hl.dsp.window.move({ workspace = tostring(destino.id), window = "address:" .. ventana.address }))
        local especial = hl.get_active_special_workspace()
        if especial and especial.name == "special:minimizadas" then
            hl.dispatch(hl.dsp.workspace.toggle_special("minimizadas"))
        end
        hl.dispatch(hl.dsp.focus({ window = "address:" .. ventana.address }))
    end)
elseif plugins.hyprbars then
    -- De vuelta en mosaico sin cerrar sesión: el plugin sigue cargado hasta que vuelvas a entrar.
    hl.config({ plugin = { hyprbars = { enabled = false } } })
end

-- Atajos de Vortex.
hl.bind("SUPER + A", hl.dsp.exec_cmd("vortex claude"))
hl.bind("SUPER + SHIFT + A", hl.dsp.event("serpantinum:toggle autohide"))
hl.bind("SUPER + G", hl.dsp.exec_cmd("vortex modo-juego alternar"))
hl.bind("SUPER + E", hl.dsp.exec_cmd("thunar"))
-- Vortexine's Shop (la tienda de apps; I de «instalar»). Super+S ya es el especial y Super+Shift+S, la captura.
hl.bind("SUPER + I", hl.dsp.exec_cmd("vortex-shop"))

-- Miku: abre el asistente de voz (o lo cierra del todo si ya está abierto). Super+O estaba libre
-- (ni Serpantinum ni atajos.lua lo usan); aun así está en «reemplazados», por si una actualización de
-- Serpantinum lo estrena.
hl.bind("SUPER + O", hl.dsp.exec_cmd("vortex-miku"))

-- Hoja de atajos (1.7.7): el panel «keybinds» del shell, con los atajos de shell/src/assets/atajos.json
-- (pruebas/atajos.lua comprueba que cada uno exista). F1 es la tecla de ayuda de siempre.
hl.bind("SUPER + F1", hl.dsp.event("serpantinum:toggle keybinds"))

-- Vortex 1.8: copiar el texto de una zona de la pantalla (OCR, bin/vortex-texto). T de «texto».
hl.bind("SUPER + SHIFT + T", hl.dsp.exec_cmd("vortex-texto"))
-- 4.0: traducir lo que tienes seleccionado con la IA local (vortex-traducir, Rust). T de «traducir».
hl.bind("SUPER + ALT + T", hl.dsp.exec_cmd("vortex-traducir"))
-- Vortex 2.7: dictar en cualquier app (bin/vortex-dictar); otra vez corta. D de «dictar».
hl.bind("SUPER + SHIFT + D", hl.dsp.exec_cmd("vortex-dictar"))

-- Vortex 1.8: la biblioteca de juegos (Steam, Heroic y las apps de juegos, con portadas).
hl.bind("SUPER + SHIFT + G", hl.dsp.event("serpantinum:toggle juegos"))

-- 4.5: volver a abrir la última app que cerraste (el gestor las anota; otra vez, la anterior). R de «reabrir».
hl.bind("SUPER + SHIFT + R", hl.dsp.exec_cmd("vortex reabrir"))

-- Atajos de teclado de Mike (atajos.lua).
local ok_registro, fallo_registro = pcall(atajos.registrar)
if not ok_registro then avisar_atajos(fallo_registro) end

-- 3.3: el perfil de rendimiento (Ajustes → Pantalla o «vortex rendimiento»). Ultra no cambia nada. Va antes de
-- hypr-mio.lua para que lo tuyo siga ganando.
local f_perfil = io.open(home .. "/.config/vortex/rendimiento")
local perfil = f_perfil and f_perfil:read("l") or "ultra"
if f_perfil then f_perfil:close() end
if perfil == "alto" then
    hl.config({ decoration = { blur = { enabled = false } } })
elseif perfil == "medio" or perfil == "bajo" then
    hl.config({ animations = { enabled = false }, decoration = { blur = { enabled = false } } })
end

-- 4.4: el filtro de pantalla para daltonismo (Ajustes → Pantalla o «vortex daltonismo»). Un shader que
-- corrige los colores de todo: escritorio, apps y juegos. Va aquí para que cada «hypr reload» (modo juego,
-- modo IA, batería) lo vuelva a poner.
local f_dalt = io.open(home .. "/.config/vortex/daltonismo")
local dalt = f_dalt and f_dalt:read("l") or ""
if f_dalt then f_dalt:close() end
local filtros = { protanopia = true, deuteranopia = true, tritanopia = true, grises = true }
if filtros[dalt] then
    hl.config({ decoration = { screen_shader = "/usr/share/serpantinum/src/assets/shaders/pantalla/daltonismo-" .. dalt .. ".frag" } })
end

-- 5.0: lo que se queda en todos los escritorios (el mouse y los monitores que pusiste en Mac, Windows 11 o KDE
-- Plasma). Lo escribe vortex-escritorio; va antes de hypr-mio.lua para que lo tuyo siga ganando.
pcall(dofile, home .. "/.config/vortex/hypr-comunes.lua")
pcall(dofile, home .. "/.config/vortex/hypr-mio.lua")
