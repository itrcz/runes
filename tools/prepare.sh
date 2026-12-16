#!/bin/sh
# Из архива читаем только содержимое одного ROM, не доверяя путям внутри ZIP.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
input=${1:?Укажите путь к .zip или .nes}
case "$input" in /*) ;; *) input="$PWD/$input";; esac
name=$(basename "$input")
base="$root/${name%.*}"
mkdir -p "$root/build"
tmp=$(mktemp "$root/build/rom.XXXXXXXX")
trap 'rm -f "$tmp"' EXIT
case "$input" in
    *.[zZ][iI][pP])
        unzip -p "$input" '*.[nN][eE][sS]' | head -c 40977 > "$tmp" ;;
    *.[nN][eE][sS]) head -c 40977 "$input" > "$tmp" ;;
    *) echo "Нужен .nes или .zip"; exit 1 ;;
esac
[ "$(wc -c < "$tmp")" -le 40976 ] || { echo "Нужен один NROM"; exit 1; }
if [ -e "$base.nes" ] && ! cmp -s "$tmp" "$base.nes"; then
    echo "Другой ROM с таким именем уже существует"; exit 1
fi
clang -O2 -fobjc-arc -framework Cocoa "$root/tools/extract.m" -o "$root/build/extract"
mkdir -p "$base.hd/source/tiles" "$base.hd/png"
cd "$base.hd/source"
"$root/build/extract" "$tmp"
cp -n "$tmp" "$base.nes" || cmp -s "$tmp" "$base.nes"
printf 'Папка с тайлами и образцами: %s\n' "$PWD"
