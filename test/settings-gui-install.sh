#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The settings window imports its top-level modules by name, so each one must be installed next to
# main.py; a missing one only shows when a user opens the window.
set -u
build=${1:?usage: settings-gui-install.sh <build dir> <source dir>}
src=${2:?usage: settings-gui-install.sh <build dir> <source dir>}
dest=$(mktemp -d)
trap 'rm -rf "$dest"' EXIT
DESTDIR=$dest cmake --install "$build" >/dev/null || exit 1
gui=$(find "$dest" -type d -path '*/fcitx5-ngosen/settings-gui' | head -1)
[ -n "$gui" ] || {
    echo "settings-gui not installed" >&2
    exit 1
}
# The commands must run with the Python CMake was told to use, else the system one.
want=$(sed -n 's/^NGOSEN_PYTHON:FILEPATH=//p' "$build/CMakeCache.txt")
[ -z "$want" ] && [ -x /usr/bin/python3 ] && want=/usr/bin/python3
fail=0
for f in "$src"/settings-gui/*.py; do
    name=$(basename "$f")
    [ -f "$gui/$name" ] || {
        echo "not installed: $name" >&2
        fail=1
    }
done
# Each command in bin runs a script from the settings window's directory.
for cmd in fcitx5-ngosen-settings ngosen-check ngosen-save-log ngosen-toggle; do
    launcher=$(find "$dest" -path "*/bin/$cmd" | head -1)
    if [ ! -x "$launcher" ]; then
        echo "not installed: bin/$cmd" >&2
        fail=1
        continue
    fi
    # Run with a named Python, not the first python3 in PATH, which may lack python-dbus.
    python=$(sed -n 's/^exec "\([^"]*\)" "[^"]*".*/\1/p' "$launcher")
    script=$(sed -n 's/^exec "[^"]*" "\([^"]*\)".*/\1/p' "$launcher")
    if [ -n "$want" ] && [ "$python" != "$want" ] || [ ! -x "$python" ]; then
        echo "bin/$cmd runs ${python:-no Python}, not ${want:-an executable Python}" >&2
        fail=1
    fi
    [ -f "$dest$script" ] || {
        echo "bin/$cmd runs a missing script: ${script:-none}" >&2
        fail=1
    }
done
exit $fail
