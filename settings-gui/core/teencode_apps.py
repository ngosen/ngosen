# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps where the user turned teencode on from the mode menu."""

from i18n import _

from core.app_list import AppList, menu_key


def toggle_hint(menu_keys, teencode_key):
    """How to turn teencode on for one app, with the keys the user set (ModeMenuKey, ShortcutTeencode)."""
    menu = menu_key(menu_keys)
    if not menu or not teencode_key:
        return _("Set a mode menu key and a teencode key on the Modes page to turn teencode on.")
    return _(
        "Teencode keeps words like zậy, đag and nhữg instead of restoring the keys typed. In the"
        " app you are typing in, press {menu} then {key} to turn it on or off for that app."
    ).format(menu=menu, key=teencode_key)


class TeencodeApps(AppList):
    def __init__(self, dbus):
        super().__init__(dbus, "teencode_apps")
