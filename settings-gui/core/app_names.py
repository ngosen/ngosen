# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The names people know apps by, from the .desktop files installed on this machine."""

import os
import shlex

from i18n import configured_language

# Programs that run another one, so their name says nothing about the app.
RUNNERS = {"env", "sh", "bash", "flatpak", "snap", "python3", "python", "java", "wine", "electron"}


def data_dirs(env=os.environ):
    home = env.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    shared = env.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    flatpak = [
        os.path.expanduser("~/.local/share/flatpak/exports/share"),
        "/var/lib/flatpak/exports/share",
    ]
    snap = "/var/lib/snapd/desktop"
    return [home, *(d for d in shared.split(":") if d), *flatpak, snap]


def _entry(path):
    """The [Desktop Entry] keys of a file, or {} when it cannot be read."""
    keys = {}
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            inside = False
            for line in f:
                line = line.strip()
                if line.startswith("["):
                    if inside:
                        break
                    inside = line == "[Desktop Entry]"
                elif inside and "=" in line and not line.startswith("#"):
                    key, value = line.split("=", 1)
                    keys[key.strip()] = value.strip()
    except OSError:
        return {}
    return keys


def _program(command):
    try:
        words = shlex.split(command)
    except ValueError:
        return ""
    program = os.path.basename(words[0]) if words else ""
    return "" if program in RUNNERS else program


class AppNames:
    """Looks an app up by what it calls itself to an input method; reads the files once."""

    def __init__(self, dirs=None):
        self.dirs = dirs
        self._by_id = None

    def _load(self):
        self._by_id, self._by_class, self._by_program = {}, {}, {}
        own_language = "Name[vi]" if configured_language() == "Vietnamese" else "Name"
        for base in self.dirs if self.dirs is not None else data_dirs():
            root = os.path.join(base, "applications")
            for folder, _folders, files in os.walk(root):
                for file in sorted(files):
                    if not file.endswith(".desktop"):
                        continue
                    path = os.path.join(folder, file)
                    # A file in a subfolder is named by its path, with dashes.
                    ident = os.path.relpath(path, root)[: -len(".desktop")].replace(os.sep, "-")
                    if ident.lower() in self._by_id:
                        continue
                    entry = _entry(path)
                    name = entry.get(own_language) or entry.get("Name")
                    self._by_id[ident.lower()] = name
                    if not name or entry.get("Hidden") == "true":
                        continue
                    self._by_class.setdefault(entry.get("StartupWMClass", "").lower(), name)
                    # Entries kept out of menus are often one of a program's many tasks.
                    if entry.get("NoDisplay") != "true":
                        program = _program(entry.get("Exec", ""))
                        self._by_program.setdefault(program.lower(), name)

    def name(self, app):
        """The app's name, or app itself when no installed file tells one."""
        if self._by_id is None:
            self._load()
        key = app.lower()
        if not key:
            return app
        return self._by_id.get(key) or self._by_class.get(key) or self._by_program.get(key) or app
