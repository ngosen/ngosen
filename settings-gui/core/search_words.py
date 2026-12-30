# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Names people look a setting up by that its title does not hold."""

from i18n import N_, _

from core.text import fold

SEARCH_WORDS = {
    "Mode": (N_("Sen"), N_("Preedit")),
    "ToggleKey": (
        N_("English"),
        N_("Vietnamese"),
        "Ctrl+Shift",
        "ngosen-toggle",
        N_("Game"),
        N_("Desktop shortcut"),
    ),
    # The Vietnamese titles these two had, for people following an older guide.
    "AutoNonVnRestore": (N_("Spelling"), N_("English"), "Tự khôi phục từ gõ sai"),
    "PreferEnglish": (N_("Spelling"),),
    "DropExtraKeys": (N_("Spelling"),),
    "FixMisspellings": (N_("Spelling"),),
    "FixTypos": (N_("Spelling"), "Sửa chữ gõ sai"),
    "EnableDictionary": (N_("Spelling"),),
    "EnableMacro": ("macro",),
    "EnableCustomKeymap": (N_("Keymap"),),
}
# Choices so many settings share that they would find nearly all of them.
COMMON_CHOICES = (N_("Disabled"), N_("None"))


def known_by(words, title, key, choices):
    """Whether the title, the choices on screen and the usual names together hold every word."""
    common = {_(choice) for choice in COMMON_CHOICES}
    names = [title, *(c for c in choices if c not in common)]
    for name in SEARCH_WORDS.get(key, ()):
        names += [name, _(name)]
    names = [fold(name) for name in names]
    return all(any(word in name for name in names) for word in words)
