# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""How to switch English/Vietnamese from a desktop shortcut, which needs no text field."""

import os
import shutil
from typing import NamedTuple

from i18n import N_, _

from core.hotkeys import pretty_format_hotkey_parts

COMMAND = "ngosen-toggle"
MODIFIERS = ("Control", "Alt", "Super", "Shift")

NIRI, HYPRLAND, SWAY = "niri", "hyprland", "sway"
SOCKETS = {
    NIRI: "NIRI_SOCKET",
    HYPRLAND: "HYPRLAND_INSTANCE_SIGNATURE",
    SWAY: "SWAYSOCK",
}

INTRO = N_(
    "The key works while a text field has focus. To switch in a game or on the desktop too,"
    " give a desktop shortcut this command."
)
# Where each desktop adds a shortcut that runs a command.
PLACES = {
    NIRI: N_("In niri, add this line inside binds { } in config.kdl:"),
    HYPRLAND: N_("In Hyprland, add this line to {file}:"),
    SWAY: N_("In Sway, add this line to its config file:"),
    "KDE": N_("In System Settings, open Keyboard, then Shortcuts, and add a command:"),
    "GNOME": N_(
        "In Settings, open Keyboard, then View and Customize Shortcuts, then Custom Shortcuts,"
        " and add this command:"
    ),
    "X-CINNAMON": N_(
        "In System Settings, open Keyboard, then Shortcuts, then Custom Shortcuts, and add this"
        " command:"
    ),
    "XFCE": N_("In Settings, open Keyboard, then Application Shortcuts, and add this command:"),
}
ANYWHERE = N_("Add this command to the keyboard shortcuts of your desktop:")


class Guide(NamedTuple):
    text: str
    # What the Copy button copies: a line for a config file, or the command alone.
    command: str


def _desktop(env):
    names = [name for name in env.get("XDG_CURRENT_DESKTOP", "").upper().split(":") if name]
    # The first name is the desktop's own; the rest say what it is like, as in Budgie:GNOME.
    for name in names[:1]:
        if name.lower() in SOCKETS:
            return name.lower()
        if name == "UBUNTU" and "GNOME" in names:
            return "GNOME"
        return name
    # A compositor started from a console may set only its socket.
    return next((desktop for desktop, socket in SOCKETS.items() if env.get(socket)), "")


def _uses_lua(env):
    config = env.get("XDG_CONFIG_HOME") or os.path.join(env.get("HOME", ""), ".config")
    folder = os.path.join(config, "hypr")
    # Hyprland reads the Lua file when both are there, and newer versions read nothing else.
    return os.path.exists(os.path.join(folder, "hyprland.lua")) or not os.path.exists(
        os.path.join(folder, "hyprland.conf")
    )


def _modifiers_alone(hotkey):
    """The modifiers of a key made of nothing else, such as Control+Shift+Shift_L."""
    held = set()
    for part in hotkey.split("+"):
        name = part.removesuffix("_L").removesuffix("_R")
        if name not in MODIFIERS:
            return frozenset()
        held.add(name)
    return frozenset(held)


def _taken(model):
    """The modifiers that do something when tapped alone. The desktop keeps the last key of a
    shortcut to itself, so a shortcut held with just these looks like such a tap."""
    lock = {"Shift": "Shift", "Ctrl": "Control", "Alt": "Alt"}.get(
        model.value_of("LockWordModifier")
    )
    taken = [_modifiers_alone(key) for key in model.hotkeys("ToggleKey")]
    taken.append(frozenset({lock} if lock else ()))
    return [keys for keys in dict.fromkeys(taken) if keys]


def _shown(modifiers):
    ordered = "+".join(name for name in MODIFIERS if name in modifiers)
    return "+".join(pretty_format_hotkey_parts(ordered + "+Z")[:-1]) + "+…"


def guide(model, env=os.environ, which=shutil.which):
    """The guide for the desktop running now, or None when the command is not installed."""
    if not which(COMMAND):
        return None
    taken = _taken(model)
    alt = {"Alt"} not in taken
    desktop = _desktop(env)
    place = _(PLACES.get(desktop, ANYWHERE))
    command = COMMAND
    # Held keys repeat in niri and Sway, which would switch back and forth.
    if desktop == NIRI:
        command = f'{"Alt" if alt else "Super"}+Z repeat=false {{ spawn "{COMMAND}"; }}'
    elif desktop == SWAY:
        command = f"bindsym --no-repeat {'Mod1' if alt else 'Mod4'}+z exec {COMMAND}"
    elif desktop == HYPRLAND:
        key = "ALT" if alt else "SUPER"
        if _uses_lua(env):
            place = place.format(file="hyprland.lua")
            command = f'hl.bind("{key} + Z", hl.dsp.exec_cmd("{COMMAND}"))'
        else:
            place = place.format(file="hyprland.conf")
            command = f"bind = {key}, Z, exec, {COMMAND}"
    text = [_(INTRO)]
    if taken:
        text.append(
            _("Avoid {keys}: Ngó Sen already uses them.").format(
                keys=", ".join(_shown(keys) for keys in taken)
            )
        )
    text.append(place)
    return Guide("\n".join(text), command)
