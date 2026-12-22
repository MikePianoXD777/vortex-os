# shellcheck shell=bash
paso "Últimos detalles"

# 5.1.7: Vortexine's Lite (--lite): «vortex actualizar» no trae Vortex Studio y Android no se instala.
# «vortex completa» lo quita.
((${VORTEX_LITE:-0})) && srun install -Dm644 /dev/null /etc/vortex/lite

if [[ "$VORTEX_DRY_RUN" != 1 ]]; then
  mkdir -p "$HOME/.config/vortex"
  echo "$VORTEX_VERSION" >"$HOME/.config/vortex/version"
fi
# /etc/vortex-release: dice que esto es Vortexine's OS (las apps de la Vortex Suite lo leen para
# ofrecer su «Rendimiento Vortexine's OS») y dónde está el código, para «vortex actualizar»
# (los comandos copiados en /usr/local/bin no saben de qué carpeta salieron).
escribir_sistema /etc/vortex-release <<EOF
NAME="Vortexine's OS"
VERSION="$VORTEX_VERSION"
VORTEX_REPO="$VORTEX_DIR"
EOF

[[ -d "$VORTEX_RESPALDO" ]] && info "Tus configs anteriores quedaron en ~/${VORTEX_RESPALDO#"$HOME"/}"
info "Registro completo: $VORTEX_LOG"

printf '\n%s¡Vortexine'\''s OS instalado!%s\n' "$C_VERDE" "$C_FIN"
if ((${#FALTAN_PROPIOS[@]})); then
  aviso "Pero no se pudo instalar: ${FALTAN_PROPIOS[*]}"
  printf '      El escritorio abre y puedes usar la PC; lo que falta no va a servir todavía.\n'
  printf '      Al entrar, con internet, corre «vortex actualizar»: lo intenta otra vez.\n'
fi
cat <<'EOF'
    Después de reiniciar:
      vortex bench               mide RAM, servicios y arranque
      vortex gestor estado       qué está priorizando el gestor de recursos
      vortex fondo ARCHIVO       cambia el fondo (y los colores)
      Super+A                    habla con Claude (Espacio para hablarle con el micrófono)
      Super+O                    abre y cierra a Miku, el asistente de voz
      Super+G                    modo juego a mano
EOF

# Sin preguntar (--si, curl | bash o sin terminal) no se reinicia solo: el equipo puede
# estar en uso y perder trabajo abierto. El reinicio automático solo se ofrece con terminal.
reiniciar_defecto=s
[[ "$VORTEX_SI" == 1 || ! -t 0 ]] && reiniciar_defecto=n
if [[ "$VORTEX_DRY_RUN" != 1 ]] && preguntar "¿Reiniciar ahora?" "$reiniciar_defecto"; then
  sudo systemctl reboot
elif [[ "$reiniciar_defecto" == n ]]; then
  info "Reinicia cuando puedas para entrar a Vortexine's OS."
fi
