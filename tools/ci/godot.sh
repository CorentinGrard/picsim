#!/bin/sh
# Installs Godot for Linux in the given folder, for the automatic checks: godot.sh <folder> [templates]
# With "templates", also what is needed to make versions for players.
set -eu
folder=$1
from=https://github.com/godotengine/godot/releases/download/4.8-stable
mkdir -p "$folder"
cd "$folder"

fetch() {
    if [ ! -f "$1" ]; then
        curl -fsSL --retry 3 -o "$1.part" "$from/$1"
        mv "$1.part" "$1"
    fi
    echo "$2  $1" | sha512sum -c -
}

fetch Godot_v4.8-stable_linux.x86_64.zip 3b56f9fe8f0ea24c9af9ed820d6f7897664aef4aa0fba5fa8cfc2ed6022782bba1a7a1ca69b940e680b0e942b3e154c651db1609c9eb9c96f31f2fad8352193b
unzip -oq Godot_v4.8-stable_linux.x86_64.zip
ln -sf Godot_v4.8-stable_linux.x86_64 godot

if [ "${2:-}" = templates ]; then
    fetch Godot_v4.8-stable_export_templates.tpz 1a9f118018565249d83751c9278940b08c1c00bf5c02951a55741a122cefed497fe7178832ec3818b3887f7adab03b0e4f07b0526080325292d2a08679f7e307
    templates=${XDG_DATA_HOME:-$HOME/.local/share}/godot/export_templates/4.8.stable
    mkdir -p "$templates"
    unzip -oqj Godot_v4.8-stable_export_templates.tpz templates/version.txt \
        templates/linux_release.x86_64 templates/windows_release_x86_64.exe -d "$templates"
    rm Godot_v4.8-stable_export_templates.tpz
fi
