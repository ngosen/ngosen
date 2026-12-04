# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Apps where a key in the mode menu turned something on, as fcitx5 keeps them."""

from core import sub_tables
from core.hotkeys import pretty_format_hotkey_parts


def menu_key(menu_keys):
    """The first mode menu key (ModeMenuKey) as the window shows it, or "" when none is set."""
    keys = list(menu_keys.values()) if isinstance(menu_keys, dict) else list(menu_keys or [])
    return "+".join(pretty_format_hotkey_parts(keys[0])) if keys else ""


class AppList:
    def __init__(self, dbus, table):
        self.dbus = dbus
        self.table = table
        self.apps = self.read()

    def read(self):
        """fcitx5's list, which the keyboard may have changed since the page loaded."""
        items = self.dbus.get_sub_config_list(self.table, "Apps") or []
        return [app for app in (item.get("App", "") for item in items) if app]

    def turn_off(self, *apps):
        """Takes apps off the list in one save; returns (saved, undo) as sub_tables.remove_apps."""
        saved, undo = sub_tables.remove_apps(self.dbus, self.table, apps)
        if saved:
            self.apps = self.read()
        return saved, undo
