#!/usr/bin/env bash
# Hace los dos programas finales y los deja en «Lup.exe» y «Mr. Lup.exe». El que esté en marcha no se puede pisar, pero
# sí apartar. Llevan dentro lo que en otro ordenador habría que instalar aparte («crt-static»), y ninguna ruta de este
# (Cargo.toml).
cd "$(dirname "$0")" || exit 1
export RUSTFLAGS="-C target-feature=+crt-static"
./compilar.sh build --release --bins || exit 1
aparta() { mv -f "$1" "$2" 2>/dev/null; }
pon() { # pon <nombre> <el que se acaba de hacer>
  # Si lo que sigue abierto es la versión de antes, esa se aparta con otro nombre.
  if [ -f "$1.exe" ] && ! aparta "$1.exe" "$1-anterior.exe"; then
    { aparta "$1-anterior.exe" "$1-abierto.exe" && aparta "$1.exe" "$1-anterior.exe"; } || { echo "Cierra $1 y vuelve a probar."; return 1; }
  fi
  cp "target/release/$2.exe" "$1.exe" && echo "Listo: $1.exe"
}
pon Lup lup && pon "Mr. Lup" mrlup
