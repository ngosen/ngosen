# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps where the user turned word suggestions on from the mode menu."""

from i18n import _

from core.app_list import AppList, menu_key


def toggle_hint(menu_keys, suggest_key):
    """How to turn word suggestions on for one app, with the keys the user set (ModeMenuKey, ShortcutSuggest)."""
    menu = menu_key(menu_keys)
    if not menu or not suggest_key:
        return _(
            "Set a mode menu key and a word suggestions key on the Keys page to turn word"
            " suggestions on."
        )
    return _(
        "With Đoán dấu, typo fixing or learning on, a small list under the cursor shows words the"
        " word being typed may become. The ; key takes the first, Tab the second. In the app you are typing in,"
        " press {menu} then {key} to turn it on or off for that app."
    ).format(menu=menu, key=suggest_key)


class SuggestApps(AppList):
    def __init__(self, dbus):
        super().__init__(dbus, "suggest_apps")
