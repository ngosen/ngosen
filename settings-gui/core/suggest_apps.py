# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps where the user turned word suggestions on from the mode menu."""

from i18n import _

from core.app_list import AppList, menu_key


def toggle_hint(menu_keys, suggest_key, lock_key=None):
    """How to turn word suggestions on for one app, with the keys the user set (ModeMenuKey,
    ShortcutSuggest, LockWordModifier)."""
    menu = menu_key(menu_keys)
    if not menu or not suggest_key:
        return _(
            "Set a mode menu key and a word suggestions key on the Modes page to turn word"
            " suggestions on."
        )
    # A tap of the lock key closes the list of a word being typed; between words it puts back
    # changed words instead. Esc closes either list, but the app also acts on Esc.
    if lock_key in ("Shift", "Ctrl", "Alt"):
        semicolon = _("To type ; right after a word, tap {key} first.").format(key=lock_key)
    else:
        semicolon = _("To type ; itself, press Esc first.")
    return _(
        "With Đoán dấu, typo fixing or learning on, a small list under the cursor shows words the"
        " word being typed may become. The ; key takes the first, Tab the second. {semicolon} In the"
        " app you are typing in, press {menu} then {key} to turn it on or off for that app."
    ).format(menu=menu, key=suggest_key, semicolon=semicolon)


class SuggestApps(AppList):
    def __init__(self, dbus):
        super().__init__(dbus, "suggest_apps")
