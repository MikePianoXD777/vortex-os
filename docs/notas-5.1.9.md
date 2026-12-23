# Vortexine's OS 5.1.9

Una revisión a fondo: casi nada nuevo a la vista, y muchas cosas que dejan de fallar.

## `vortex actualizar` aguanta todo

- **Un apagón a la mitad ya no la deja atorada:** revisa qué quedó dañado (paquetes, el código, lo compilado) y
  lo repara antes de seguir.
- Si se corta internet, espera y continúa donde iba. Si falta disco, hace lugar con lo que se vuelve a bajar
  solo; si aun así no alcanza, lo dice antes de tocar nada.
- Renueva las llaves de firma en PCs que llevan meses sin actualizar y quita candados abandonados.
- **También actualiza tus apps de Flatpak.** El aviso las contaba, pero nadie las actualizaba, y volvía a salir.
- Al final dice en corto qué se actualizó, qué faltó y qué hacer.

## Tus cosas, a salvo

- **Los ajustes ya no se pueden borrar solos:** si el archivo se daña (un apagón, el disco lleno), se recupera la
  última copia buena y te avisa.
- Con el disco lleno, agregar una tarea ya no puede cortar tu nota.
- Las partidas guardadas que pasan de 500 MB también se respaldan antes de restaurar otra.
- **Cuando se acaba la RAM**, lo que está compilando, instalando o descargando se cierra al último.

## Si el escritorio no abre

- En vez de quedarse en negro, sale un menú que dice qué pasó y deja reparar, volver a un punto anterior,
  conectarte al Wi-Fi o abrir una terminal.
- **Reparar** también encuentra los programas a los que les falta un archivo y los reinstala.
- El inicio de sesión que no aparece en un minuto cambia solo al de texto.

## Pantalla de bloqueo

- La tecla con la que despiertas la pantalla ya no se cuela en la contraseña, y lo que escribes de corrido no se
  pierde.
- Dice si la cuenta está bloqueada por intentos (y cuánto falta) y si Bloq Mayús está activado.
- Conectar o desconectar un monitor bloqueado ya no enseña el escritorio ni te come letras.

## El escritorio

- **Buscar** entiende errores de dedo y sinónimos, en el lanzador y en Ajustes («letra grande», «lag»).
- Jugando, en concentración o compartiendo pantalla, los avisos ya no suenan.
- Los visualizadores y los títulos largos descansan cuando no se ven, y el reloj ya no redibuja todo.
- Los avisos que llegan juntos ya no se quedan medio transparentes, y el volumen ya no aparece solo al entrar.
- El portapapeles busca sin acentos y pone primero lo más reciente.
- Muchos controles que fallaban en silencio ahora dicen por qué.

## Apps

- **Todo lo de Vortexine's corre en Rust**, menos la voz de Miku y Vortex Studio.
- **Local AI:** las respuestas que citan tus notas ya no se incluyen al seguir la plática con un modelo de la nube, y
  una respuesta cortada se dice en vez de pasar por completa.
- **App Installer:** reinstalar ya no pierde la versión que tenías si la nueva falla.
- **Shared:** cancelar sí cancela, y una carpeta con enlaces ya no lo cuelga.

## Instalador

- Si se cae el Wi-Fi, espera. Las NVIDIA viejas sin driver compilado arrancan con nouveau en vez de en negro.
- Junto a Windows, avisa antes de tocar nada si la partición de arranque es muy chica.
