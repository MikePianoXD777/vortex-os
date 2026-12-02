# Vortexine's OS 4.10.2

**`vortex actualizar` ya no recompila todo cada vez.**

- **Lo compilado se guarda entre actualizaciones.** Los programas en Rust (`vortex-rust` y Vortex Web) se
  compilaban en una carpeta que se borraba al terminar, así que cada actualización volvía a compilar desde
  cero todas las dependencias (cxx-qt, Qt, GTK…) y todas las apps, aunque solo hubiera cambiado una línea.
  Ahora lo compilado se queda en `~/.cache/vortex/cargo` y solo se recompila lo que cambió y lo que depende
  de eso. La primera actualización después de esta todavía compila todo una vez; las siguientes van mucho
  más rápido. Medido con Vortex Web: sin cambios, de compilar todo a **1–2 s**; con un archivo cambiado, **14 s**.
- **sqlite, cxx y cxx-qt ya no se recompilan solos.** `makepkg` pone `SOURCE_DATE_EPOCH` con la hora de cada
  corrida, y lo que compila C se rehacía cuando cambiaba (aun con la caché). Ahora se usa la fecha de
  `rust/Cargo.lock`, que solo cambia cuando cambian las dependencias.
- **Compila con más núcleos si te sobra RAM.** Antes eran siempre 2 trabajos a la vez, para no llenar la
  memoria de una PC chica. Ahora es un trabajo por cada 2 GB de RAM libre (2 como mínimo, nunca más que tus
  núcleos). Si quieres otro número, `CARGO_BUILD_JOBS` se respeta.
- **La caché no crece sin límite.** Si pasa de 25 GB (versiones viejas de dependencias que ya no se usan),
  se borra sola y se rehace en la siguiente actualización.
