#!/usr/bin/env bash
# Assemble the directory GitHub Pages serves.
#
#   website/assemble.sh <dest>
#   website/assemble.sh <dest> --with-demos <dir>
#
# <dir> is the --out directory of `cargo xtask dist --web` for the three
# single-player samples, which writes "<Name>-web" folders beside each other.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)

if [[ $# -lt 1 ]]; then
  echo "usage: website/assemble.sh <dest> [--with-demos <xtask-out>]" >&2
  exit 2
fi

dest=$1
shift
demos=

while [[ $# -gt 0 ]]; do
  case "$1" in
    --with-demos)
      demos=${2:?--with-demos needs the xtask output directory}
      shift 2
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

rm -rf "$dest"
mkdir -p "$dest"
# The maintainer README, this script, the link checker, and the Open Graph
# render source are not pages.
# es/ is the Spanish mirror and must ship with the English pages.
tar -C "$here" \
  --exclude README.md \
  --exclude assemble.sh \
  --exclude check.py \
  --exclude og.html \
  --exclude demos \
  -cf - . | tar -C "$dest" -xf -

if [[ ! -f "$dest/es/index.html" || ! -f "$dest/es/404.html" ]]; then
  echo "Spanish pages missing from assembled site: $dest/es" >&2
  exit 1
fi

copy_demo() {
  local src=$1
  local dst=$2
  local file
  for file in index.html game.js game_bg.wasm game.pak; do
    if [[ ! -f "$src/$file" ]]; then
      echo "web build incomplete ($file missing): $src" >&2
      exit 1
    fi
  done
  mkdir -p "$dst"
  cp -a "$src/." "$dst/"
}

if [[ -n "$demos" ]]; then
  copy_demo "$demos/Fanalor Platformer-web" "$dest/demos/platformer"
  copy_demo "$demos/Breakout-web" "$dest/demos/breakout"
  copy_demo "$demos/Dodge-web" "$dest/demos/dodge"
fi

echo "assembled $dest"
