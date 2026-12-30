# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The user's own copy of the Steam launcher, which starts Steam so that it hands keys to fcitx5.

Steam's window passes no keys to the input method unless LC_CTYPE is a CJK one (ngosen/ibus-ngosen#130).
"""

import hashlib
import os
import re
import tempfile

LAUNCHER = "steam.desktop"
LC_CTYPE = "LC_CTYPE=zh_CN.UTF-8"
# Debian's steam script links the user's launcher to this file of its own on the first run.
DEBIAN_LAUNCHER = os.path.join("deb-installer", LAUNCHER)
_EXEC = re.compile(r"^(Exec\s*=\s*)", re.M)
_CJK = re.compile(r"^Exec\s*=.*\bLC_(?:CTYPE|ALL)=(?:zh|ja|ko)_", re.M)
_DEBIAN_EXEC = re.compile(r"^Exec\s*=\s*/usr/games/steam\b", re.M)
_MAIN_GROUP = re.compile(r"^\[Desktop Entry\][ \t]*\n(?:(?!\[).*\n?)*", re.M)
# Holds the checksum of the rest of the file, and the link the copy replaced.
_MARK = re.compile(r"^X-NgoSen-Steam=(\w+) ?(.*)\n", re.M)

# No Steam package, its launcher as it came, ours, one the user set up the same way, and any other.
MISSING, PLAIN, OURS, ALREADY, CUSTOM = "", "plain", "ours", "already", "custom"


def _data_home(env):
    return env.get("XDG_DATA_HOME") or os.path.join(env.get("HOME", ""), ".local", "share")


def user_launcher(env):
    return os.path.join(_data_home(env), "applications", LAUNCHER)


def _read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()
    except (OSError, UnicodeDecodeError):
        return ""


def _system_launcher(env):
    # Flatpak and Snap name theirs otherwise, and are left alone.
    folders = (env.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share").split(":")
    for folder in folders:
        text = _read(os.path.join(folder, "applications", LAUNCHER)) if folder else ""
        if _starts_steam(text):
            return text
    return ""


def _starts_steam(text):
    main = _MAIN_GROUP.search(text)
    return bool(main and _EXEC.search(main.group()))


def _ready(text):
    main = _MAIN_GROUP.search(text)
    return bool(main and _CJK.search(main.group()))


def _debian_link(path):
    """Where the link Debian's steam script made points, or empty for anything else."""
    target = os.readlink(path) if os.path.islink(path) else ""
    return target if target.endswith(os.sep + DEBIAN_LAUNCHER) else ""


def _sum(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _our_mark(text):
    """The mark of a copy that is still as Ngó Sen wrote it; an edited one belongs to the user."""
    mark = _MARK.search(text)
    return mark if mark and mark.group(1) == _sum(_MARK.sub("", text, count=1)) else None


def state(env):
    path = user_launcher(env)
    text = _read(path)
    if _our_mark(text):
        return OURS
    system = _system_launcher(env)
    if not system:
        return MISSING
    if _debian_link(path):
        if not _starts_steam(text):
            return MISSING
        return ALREADY if _ready(text) else PLAIN
    if not os.path.lexists(path):
        # Before that first run Debian's launcher only installs Steam.
        if _DEBIAN_EXEC.search(system):
            return MISSING
        return ALREADY if _ready(system) else PLAIN
    return ALREADY if _ready(text) else CUSTOM


def set_up(env):
    """Writes the copy, which the desktop then uses in place of the package's launcher."""
    if state(env) != PLAIN:
        return False
    path = user_launcher(env)
    text = _EXEC.sub(rf"\1env {LC_CTYPE} ", _read(path) or _system_launcher(env))
    mark = f"X-NgoSen-Steam={_sum(text)} {_debian_link(path)}".rstrip()
    head = _MAIN_GROUP.search(text).start()
    head = text.index("\n", head) + 1
    return _replace(path, lambda temp: _write(temp, text[:head] + mark + "\n" + text[head:]))


def take_back(env):
    path = user_launcher(env)
    mark = _our_mark(_read(path))
    if not mark:
        return False
    target = mark.group(2)
    if target and os.path.exists(target):
        return _replace(path, lambda temp: os.symlink(target, temp))
    try:
        os.unlink(path)
        return True
    except OSError:
        return False


def _write(path, text):
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


def _replace(path, make):
    """Puts what make(temporary path) creates at path in one step."""
    folder = os.path.dirname(path)
    try:
        os.makedirs(folder, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=folder, prefix=".steam-") as temp:
            make(os.path.join(temp, LAUNCHER))
            os.replace(os.path.join(temp, LAUNCHER), path)
        return True
    except OSError:
        return False
