# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps where the user turned teencode on from the mode menu."""

from i18n import _

from core.app_list import AppList, menu_key


def toggle_hint(menu_keys, shown):
    """How to turn teencode on for one app (ModeMenuKey, ShowModeTeencode)."""
    menu = menu_key(menu_keys)
    if not menu or str(shown).lower() != "true":
        return _(
            "To use teencode, set a mode menu key and turn on “Show teencode” on the Advanced page."
        )
    return _(
        "Teencode keeps words like zậy, đag and nhữg instead of restoring the keys typed. In the"
        " app you are typing in, press {menu} then t to turn it on or off for that app."
    ).format(menu=menu)


class TeencodeApps(AppList):
    def __init__(self, dbus):
        super().__init__(dbus, "teencode_apps")
