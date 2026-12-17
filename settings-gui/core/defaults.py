# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Puts every setting, table and remembered app mode back to what a new install has."""

from i18n import _

from core.app_modes import LISTS, RememberedAppModes
from core.dictionary import Dictionary
from core.emoji_words import EmojiWords
from core.keymap import Keymap
from core.macros import MacroTable
from core.settings_model import SettingsModel

# Apps turned on for Teencode or word suggestions. Writing to a table the running Ngó Sen lacks is
# accepted and dropped, so an older one needs no check.
APP_LISTS = ("teencode_apps", "suggest_apps")
# What a reset clears for each app, beyond the remembered modes.
PER_APP_LISTS = ("emoji_apps", *APP_LISTS)


def restore(dbus):
    """Saves the defaults. False when a part of them was not saved, so the window can say so."""
    model = SettingsModel(dbus)
    if not model.load():
        return False
    for key, value in model.reset_values().items():
        if model.current.get(key) != value:
            model.set(key, value)
    ok = model.save()
    for table in (MacroTable(dbus), Keymap(dbus)):
        table.load()
        table.reset()
        ok = table.save() and ok
    app_modes = RememberedAppModes(dbus)
    app_modes.restore_defaults()
    ok = app_modes.save_data() and ok
    emoji = EmojiWords(dbus)
    emoji.restore_defaults()
    ok = emoji.save() and ok
    ok = emoji.save_apps() and ok
    for path in APP_LISTS:
        ok = dbus.set_sub_config_list(path, "Apps", []) and ok
    return _restore_dictionary(dbus) and ok


def per_app_in_use(dbus):
    """Whether an app has a mode, Emoji, Teencode or word suggestions of its own, which a reset clears."""
    tables = [*LISTS, *((path, "Apps") for path in PER_APP_LISTS)]
    return any(dbus.get_sub_config_list(path, key) for path, key in tables)


def warning(model):
    """What a reset does beyond the settings the user can see on the pages."""
    cleared = _(
        "Macros, words added to the dictionary, custom keys, emoji words and what is"
        " remembered for each app, except Vim mode and LaTeX symbols, are cleared too. You can"
        " undo this right after."
    )
    kept = _(
        "What Đoán dấu learned is kept, and so is whether it learns; Forget all on the Word"
        " guessing page clears it."
    )
    cleared = f"{cleared} {kept}"
    if not model.metadata or model.toggle_is_ctrl_shift():
        return cleared
    note = _("The key that switches between Vietnamese and English goes back to Ctrl+Shift.")
    return f"{note} {cleared}"


def _restore_dictionary(dbus):
    dictionary = Dictionary(dbus)
    dictionary.load()
    # A file read only in part is left alone rather than replaced by the bundled words.
    if dictionary.load_failed:
        return False
    dictionary.reset()
    try:
        return dictionary.save()
    except OSError:
        return False
