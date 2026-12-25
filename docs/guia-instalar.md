# Cómo instalar Vortexine's OS (guía fácil)

> **⚠️ Lee esta guía completa antes de empezar.** Instalar un sistema operativo cambia los discos de tu
> computadora: si te saltas un paso o eliges lo que no es, puedes borrar tus archivos o dejar la PC sin arrancar.
> Respalda lo importante. Vortexine's OS se ofrece **tal cual, sin garantía**: lo instalas bajo tu propia
> responsabilidad.

Para quien casi no le sabe a Windows. Vas paso por paso, sin saltarte ninguno. Tarda **una hora más o menos**,
y la mitad es esperar a que algo se baje.

Si en algún paso no ves lo que dice la guía, **detente** y pide ayuda (al final dice dónde). No le des clic a
cosas al azar.

---

## Lo que necesitas

- **Una PC o laptop** con al menos **4 GB de RAM** (mejor 8 GB) y **30 GB libres** en el disco.
- **Una USB de 8 GB o más.** Se borra todo lo que tenga: saca antes lo que quieras guardar.
  ¿No tienes USB? Instálalo con esta guía: [Instalar junto a Windows sin USB](guia-sin-usb.md).
- **Internet, también mientras se instala:** el instalador baja ahí lo más nuevo. Mejor con cable o con un Wi-Fi que
  jale bien.
- **Una hora** sin prisa, con la laptop conectada a la corriente.

## Primero elige: ¿qué pasa con Windows?

| | **A. Solo Vortexine's OS** | **B. Junto a Windows** |
|---|---|---|
| Qué pasa | Se **borra todo** el disco: Windows, juegos, fotos, todo. | Windows se queda. Al prender eliges cuál usar. |
| Qué tan fácil | Fácil. Es esta guía. | Más pasos: esta guía hasta el paso 3, luego [la guía junto a Windows](guia-dual-boot.md) (te avisa cuándo). |
| Para quién | PC que no tiene nada importante, o que ya respaldaste. | Si todavía necesitas Windows para algo. |

> **¿No estás seguro?** Elige **B**, o **pruébalo primero sin instalar**: la USB abre Vortexine's OS completo sin
> tocar tu disco (paso 4). Si no te convence, quitas la USB, reinicias y tu PC sigue igual que antes.

---

## Paso 1. Respalda lo importante

Copia a otra USB, a un disco externo o a la nube (Google Drive, OneDrive) tus **fotos, documentos, tareas y
partidas guardadas**. Con la opción **A** todo lo del disco se borra y **no se puede recuperar**.

## Paso 2. Baja Vortexine's OS

Vortexine's OS viene en un solo archivo llamado **ISO**. Pesa casi 3 GB.

1. Entra a: <https://www.mediafire.com/file/frii3mdyw9pxezj/vortexines-os-2026.12.22-x86_64.iso/file>
2. Da clic en el botón azul de descarga (**Download**). Si se abre otra pestaña con anuncios, ciérrala: el
   archivo bueno se llama **`vortexines-os-2026.12.22-x86_64.iso`**.
3. Espera a que termine. Queda en tu carpeta **Descargas**.
4. **Revisa que bajó bien** (opcional, pero evita problemas):
   1. Abre la carpeta **Descargas**, da clic arriba en la barra donde dice «Descargas», escribe **cmd** y presiona
      **Enter**. Se abre una ventana negra.
   2. Copia esto, pégalo con **clic derecho** y presiona **Enter**:

      ```
      certutil -hashfile vortexines-os-2026.12.22-x86_64.iso SHA256
      ```

   3. Debe salir exactamente `ad91a0a8cbe70bee4f7c6af6e7bb2ebea7f867c3091add8e8d8f154399fd4e88`. Si sale otra
      cosa, la descarga se cortó: borra el archivo y bájalo otra vez.

> Si cuando instales ya salió una versión más nueva, no te preocupes: la primera vez que entras se pone sola en la
> más nueva (paso 7).

## Paso 3. Haz la USB

1. Conecta la USB.
2. Entra a <https://rufus.ie>, baja **Rufus** (sirve el que dice «Portable») y ábrelo. Si Windows pregunta si
   quieres que haga cambios, di **Sí**. Si pregunta por actualizaciones de Rufus, di **No**.
3. En **Dispositivo**, elige tu USB. Fíjate en el tamaño: que sea la USB y no otro disco.
4. En **Elección de arranque**, da clic en **SELECCIONAR** y elige `vortexines-os-2026.12.22-x86_64.iso` de tu carpeta
   Descargas.
5. Lo demás no lo toques. Da clic en **EMPEZAR**.
6. Si sale una ventana que dice «Imagen ISOHybrid detectada», elige **«Escribir en modo Imagen DD»** → **OK**.
7. Te avisa que se borrará la USB → **Aceptar**.
8. Espera a que la barra verde diga **PREPARADO**. Cierra Rufus.

> **¿Elegiste B (junto a Windows)?** Antes del paso 4, todavía en Windows, haz el **paso 1** de
> [la guía junto a Windows](guia-dual-boot.md#1-en-windows-preparar): le hace espacio a Vortexine's OS en tu disco.

## Paso 4. Prende la PC desde la USB

**Antes, apaga Secure Boot** (la ISO no viene firmada y, si está prendido, la PC no la arranca):

1. **Si elegiste B (junto a Windows) y Windows tiene BitLocker:** antes, en Windows, busca «Administrar
   BitLocker» → **«Suspender la protección»**. Si no, al apagar Secure Boot Windows te pedirá la clave de
   recuperación.
2. Apaga la PC. Préndela presionando **muchas veces seguidas** la tecla de la BIOS: **Supr (Del)** o **F2** (en
   HP, **Esc** y luego **F10**).
3. Busca **Secure Boot**: suele estar en **Boot** o en **Security** (en ASUS: **Boot → Secure Boot → OS Type** →
   «Other OS»).
   - **¿Sale en gris y no te deja escogerlo?** Pasa en muchas **Acer**: en **Security → Set Supervisor Password** pon
     una contraseña fácil y apúntala; con eso se destraba. Ya que lo apagues, quítala (la misma opción, y la
     contraseña nueva en blanco): si se te olvida, ya no entras a la BIOS.
4. Ponlo en **Disabled**, guarda con **F10** y confirma con **Yes** / **OK**.

> Si en Windows abres **Información del sistema** (`msinfo32`) y dice «Estado de arranque seguro: **Desactivado**»,
> ya está apagado y te saltas esto.

Con la USB conectada:

1. En Windows, abre **Inicio** → el botón de **apagar** → mantén apretada la tecla **Shift** (la flecha gorda
   de la izquierda, arriba de Ctrl) y, sin soltarla, da clic en **Reiniciar**.
2. Sale una pantalla azul de Windows. Elige **Usar un dispositivo** y luego tu **USB** (puede decir «UEFI:» y la
   marca de la USB).

   **Si no sale «Usar un dispositivo»:** apaga la PC. Al prenderla, presiona **muchas veces seguidas** la tecla
   de tu marca hasta que salga un menú, y ahí elige la USB:

   | Marca | Tecla |
   |---|---|
   | Lenovo, Dell, Acer | **F12** |
   | ASUS | **F8** o **Esc** |
   | MSI | **F11** |
   | HP | **Esc** y luego **F9** |
   | Otra o PC armada | prueba **F12**, **F11**, **F8** o **Esc** |

3. Entras al escritorio de Vortexine's OS y se abre solo el **instalador**. Aquí todavía no se ha instalado
   nada: puedes cerrar el instalador y probarlo todo lo que quieras. Para instalarlo, ábrelo otra vez con la tecla
   **Windows** → «Instalar Vortexine's OS».

> **¿Elegiste B (junto a Windows)?** Desde aquí sigue [la guía junto a Windows](guia-dual-boot.md#4-el-instalador),
> en su paso 4 («El instalador»). No elijas «Borrar disco»: borraría Windows.

## Paso 5. Instala (opción A: solo Vortexine's OS)

1. **Idioma:** Español (México) → **Siguiente**.
2. **Ubicación:** tu ciudad, por ejemplo America/Mexico_City → **Siguiente**.
3. **Teclado:** Latinoamericano, que ya viene puesto. Escribe algo en el cuadrito de prueba para ver que la
   **ñ** y los acentos salgan bien → **Siguiente**.
4. **Particiones:**
   1. Arriba, en **«Seleccionar dispositivo de almacenamiento»**, elige el **disco de la PC**, no la USB. Guíate
      por el tamaño: la USB es la chica (8, 16, 32 o 64 GB).
   2. Elige **«Borrar disco»**.
   3. **No marques «Encriptar sistema»**, a menos que quieras escribir una contraseña extra cada vez que prendas.
      En PCs viejas (de antes de 2012, sin UEFI) esa contraseña se escribe con el teclado **de Estados Unidos**: usa
      solo letras sin ñ ni acentos y números.
   4. **Siguiente.**
5. **Usuario:** tu nombre, un nombre de usuario (en minúsculas y sin espacios) y una **contraseña que no se te
   olvide**. Apúntala: la vas a usar para actualizar. Si quieres, marca «Iniciar sesión automáticamente».
6. **Edición:** **Completa** trae todo; **Lite** no trae Vortex Studio y pesa menos. Si dudas, Completa.
7. **Apps y juegos:** marca las que quieras: Steam, Discord, Minecraft (Prism Launcher), Roblox (Sober), OBS… Se bajan de
   internet, así que más apps = más tiempo. Las demás las instalas después con un clic desde **Vortexine's Shop**.
8. **Reimagined:** es la edición de paga y es opcional. Si no la tienes, dale **Siguiente**: Vortexine's OS es gratis
   y completo.
9. **Resumen:** revisa que diga el disco correcto → **Instalar** → **Install Now**.
10. Espera. Puede tardar de 10 a 40 minutos, según tu internet. No apagues la PC. Si se va el Wi-Fi, vuelve a
    conectarte: el instalador espera 15 minutos y sigue donde se quedó.
11. Cuando diga **Listo**, deja marcado «Reiniciar ahora» → **Hecho**. **Quita la USB** cuando la pantalla se
    ponga negra.

## Paso 6. La primera vez que prende

- Entra Vortexine's OS. Si tienes tarjeta NVIDIA, sus drivers se instalan solos. Si no había internet, se
  instalan la primera vez que te conectes y te avisa que reinicies.

## Paso 7. Ponlo en la versión más nueva

1. Conéctate a internet: si es por Wi-Fi, da clic en el icono de Wi-Fi de la barra y elige tu red.
2. Al entrar por primera vez se abre sola una ventana negra que lo pone en la última versión.

   *¿No se abrió, o no había internet?* Presiona **Windows + T**, escribe `vortex actualizar` y presiona **Enter**.
3. Te pide **tu contraseña**. **Al escribirla no se ve nada, ni puntitos**: es normal. Escríbela completa y
   presiona **Enter**.
4. Si pregunta algo con **[Y/n]**, presiona **Enter**.
5. Cuando diga **«Listo: ya tienes la última versión. Presiona Enter para cerrar.»**, presiona **Enter**.
   La pantalla parpadea un momento: es el escritorio cargando lo nuevo.

Desde ahí, cada vez que salga **«Hay actualizaciones»**, das clic en **Actualizar** y ya.

---

## Lo básico para empezar

- **Tecla Windows:** abre el menú para buscar y abrir apps.
- **Windows + T:** una terminal (la ventana negra). Casi nunca la vas a necesitar.
- **Vortexine's Shop:** la tienda. Ahí bajas apps con un clic, sin contraseña.
- **Algo no funciona:** búscalo con la tecla Windows. Revisa los problemas comunes y los arregla.

## Si algo sale mal

- **La USB no sale en el menú:** hazla otra vez con Rufus en **modo Imagen DD**, o conéctala en otro puerto (en
  PC de escritorio, uno de atrás).
- **La PC prende directo en Windows:** no le diste a tiempo a la tecla. Apágala y presiónala muchas veces desde
  que la prendes (tabla del paso 4).
- **La PC no arranca desde la USB o sale un error de «Secure Boot» / «Security violation»:** Secure
  Boot sigue prendido. Apágalo (inicio del paso 4).
- **Windows pide una «clave de recuperación de BitLocker»** (si elegiste B): es la llave de tu disco. Está en
  <https://account.microsoft.com/devices/recoverykey>, con la cuenta Microsoft de esa PC.
- **Después de instalar, la PC se va directo a la BIOS (o dice que no hay sistema):** no está rota, solo perdió la
  entrada de arranque (pasa en algunas Dell, HP y Lenovo). En la BIOS, en el arranque (**Boot Sequence** o
  **Boot Priority**): que esté en **UEFI** (no Legacy) y con **Secure Boot** apagado. Si no aparece
  **vortex-os** ni **Linux Boot Manager**, usa **Add Boot Option** y elige el archivo
  `EFI\systemd\systemd-bootx64.efi` (o `EFI\BOOT\BOOTX64.EFI`), ponla primero y guarda.
- **Sale una pantalla negra con letras: «Vortexine's OS no pudo abrir el escritorio»:** tus archivos están bien.
  Escribe **1** y Enter para intentar otra vez. Si vuelve a salir, **2** (Reparar): baja lo que falte; si no tienes
  internet, primero **5** para conectarte. **3** regresa a como estaba antes de un cambio.
- **Pantalla negra sin nada:** espera 2 minutos. Vortexine's OS se da cuenta solo y te enseña el inicio de sesión de
  letras o el menú de arriba.
- **No te acuerdas de qué opción elegir en el instalador:** no le des a **Instalar**. Mientras no le des, no se
  ha borrado nada.

**¿Necesitas ayuda?** Escríbenos en <https://github.com/MikePianoXD777/vortex-os/issues> → **New issue**. Cuenta
en qué paso vas, qué ves en la pantalla (una foto con el cel sirve) y la marca y modelo de tu PC.
