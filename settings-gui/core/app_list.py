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
        self.apps = []
        self.read()

    def read(self):
        """fcitx5's list, which the keyboard may have changed since the page loaded."""
        try:
            self.apps = sub_tables.apps_in(sub_tables.read(self.dbus, self.table, "Apps") or [])
        except sub_tables.ReadFailed:
            # A failed read is not "on in no app", so the last list read stays.
            pass
        return self.apps
