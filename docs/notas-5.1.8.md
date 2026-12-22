# Vortexine's OS 5.1.8

## La ISO nueva: una sola, de ~2.5 GB

- **Más chica:** trae lo necesario para arrancar e instalar (el escritorio de Vortex, el instalador, Wi-Fi y
  cable, y el driver de NVIDIA) y **baja lo demás de internet al instalar**. La 4.5.2 pesaba 8.6 GB porque
  se llevaba compilaciones que no hacían falta.
- **Hace falta internet para instalar.** Si no hay, el instalador lo dice y abre el panel de Wi-Fi.
- **NVIDIA desde el USB:** el live ya trae el driver abierto de NVIDIA (RTX 20 en adelante y GTX 16); las
  tarjetas más viejas usan nouveau. Al instalar se deja el que toca.
- **Completa o Lite:** el instalador pregunta cuál. Lite es para discos chicos, sin Vortex Studio ni
  Android; se cambia después con `vortex completa`.
- **Vortex Reimagined desde el instalador:** una página con lo que trae, su precio y un QR para comprarla.
  Si ya tienes tu clave, la pegas ahí y se activa al terminar; si no, se activa después en Ajustes → General.
- **Programación** (Java, Node, Go, Zed, Neovim, GitHub CLI) ahora es opcional en «Apps y juegos».
- **«¿Qué va a pasar con tu disco?»:** después de elegir el disco, el instalador te dice en grande si se borra todo,
  si Windows se queda o qué partición se pierde. Nada se toca hasta que presionas «Instalar».
- **Controles de Xbox**, opcionales en «Apps y juegos»: uno para Bluetooth (xpadneo) y otro para el adaptador
  USB de Microsoft (xone). El del adaptador apaga los controles de Xbox 360 y muchos genéricos por cable, así
  que solo márcalo si lo tienes. Los de PlayStation y Switch no necesitan nada.
- **La última versión desde el primer día:** la primera vez que entras se abre una terminal con
  `vortex actualizar` para dejar Vortexine's en su versión más nueva.
- Arreglado lo del issue #3: después de instalar sin «Iniciar sesión automáticamente» la pantalla se
  quedaba en negro.

## La PC ya no se congela cuando se acaba la RAM

- En PCs con 16 GB o menos se pone sola una **memoria de respaldo en el disco**. Se usa al final, cuando ya se
  llenaron la RAM y zram: la PC se pone lenta en vez de quedarse trabada.
- Cuida el espacio: ocupa como mucho el 10 % del disco (8 GB de tope) y no se pone si no queda espacio de sobra.
- `vortex swap estado` dice cómo está y `vortex swap apagar` la quita para siempre.

## Local AI con modelos de la nube

- En Ajustes → «Modelos en la nube» pegas tu llave de API y platicas con esos modelos desde la misma app:
  OpenRouter, OpenAI, Anthropic, Gemini, Groq, DeepSeek, Mistral o cualquiera compatible con OpenAI.
- La llave se queda en tu PC, en un archivo que solo tú puedes leer. Lo que escribas con un modelo de la nube
  sí se le manda a ese proveedor; las notas de tu vault, no.

## Arreglos

- **Los monitores ya no se desacomodan:** al cambiar la escala o prender una pantalla en Ajustes → Pantalla, se
  queda en su lugar y las de al lado se recorren. Antes se iba al final de la fila.
- **Miku:** si Claude se estaba actualizando justo al preguntarle, a veces creía que no había sesión.
- **`vortex actualizar` se destraba solo:** si una actualización de antes dejó archivos que el sistema no tiene
  anotados, dice cuáles son, revisa que no sean de nadie más y ofrece terminar. Si el problema es que los
  repositorios van a medias, también lo dice, para que no fuerces nada.
