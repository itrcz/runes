#!/bin/sh
# По умолчанию только пересобираем атлас, не трогая правки отдельных PNG.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
dir=${1:?Укажите папку .hd}
mkdir -p "$root/build"
clang -O2 -fobjc-arc -framework Cocoa "$root/tools/pack.m" -o "$root/build/pack"
cd "$dir"
if [ "${2:-}" = "--slice" ]; then
    mkdir -p png
    "$root/build/pack"
else
    "$root/build/pack" --build
fi
printf 'Собран %s/atlas.bgra\n' "$PWD"
