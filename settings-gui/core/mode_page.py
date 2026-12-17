# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the Modes page says about each mode, shared by the Qt and GTK windows."""

import os

from i18n import _

from core import per_app, sub_tables
from core.catalog import HIDDEN_FROM_MENU
from core.per_app_page import apps_on_text

SWITCH_TABLES = {
    "Emoji": per_app.EMOJI,
    "Suggest": per_app.SUGGEST,
    "Teencode": per_app.TEENCODE,
    "Vim": per_app.VIM,
    "Latex": per_app.LATEX,
}


def switch_apps(dbus, config_dir=None):
    """Per switch, the line naming the apps it is on in; empty when fcitx5 cannot be read."""
    config_dir = config_dir or os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
    try:
        found = per_app.read(dbus, config_dir)
    except sub_tables.ReadFailed:
        return {}
    return {
        mode: apps_on_text([s for app in found.apps for s in app.values.get(table, {})])
        for mode, table in SWITCH_TABLES.items()
    }


def hidden_note(mode, values):
    """(line, setting to open) when the engine leaves the mode out of its menu, else None."""
    if mode not in HIDDEN_FROM_MENU:
        return None
    keys, text = HIDDEN_FROM_MENU[mode]
    if any(str(values.get(key, "False")).lower() == "true" for key in keys):
        return None
    return _(text), keys[0]
