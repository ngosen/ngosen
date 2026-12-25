# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Backup files holding every Ngó Sen setting, as JSON."""

import json
import os
from datetime import datetime

from i18n import _

from core import dictionary, learned, macros, sub_tables, windows_backup
from core.chat_shorthand import ChatShorthand
from core.ngosen_call import CallError
from core.settings_snapshot import SHOWN_MARKS, local_dict_path

COMPONENTS = (
    "config",
    "macros",
    "keymaps",
    "rules",
    "switches",
    "teencode_apps",
    "vim_apps",
    "latex_apps",
    "input_method_apps",
    "charset_apps",
    "dictionary",
    "dictionary_added",
    "kept_shorthand",
    "learned",
)
# In a backup whose macros with symbols hold the scopes their user wants; the IBus edition writes
# the same.
MACRO_SYMBOLS_SCOPED = "macro_symbols_scoped"

SUB_CONFIGS = {
    "macros": ("ngosen-macro", "Macro"),
    "keymaps": ("custom_keymap", "CustomKeymap"),
    "rules": ("app_rules", "Rules"),
    "switches": ("app_switches", "Switches"),
    "teencode_apps": ("teencode_apps", "Apps"),
    "vim_apps": ("vim_apps", "Apps"),
    "latex_apps": ("latex_apps", "Apps"),
    "input_method_apps": ("input_method_apps", "Apps"),
    "charset_apps": ("charset_apps", "Apps"),
}


# Tables keyed by app, where a row without one would clear what the user has.
APP_LISTS = ("teencode_apps", "vim_apps", "latex_apps", "input_method_apps", "charset_apps")

# What older backups hold for features since removed: tables, and switches off unless turned on.
RETIRED_TABLES = ("emoji_words", "emoji_apps", "suggest_apps")
RETIRED_SWITCHES = ("BackspaceRemovesTone", "EmojiBuiltinWords", "GuessSayings", "ToneEndsWord")


def export(dbus, path, with_learned=False):
    """Writes all settings to path, and what Đoán dấu learned too when asked; raises OSError or
    ValueError on failure."""
    config = dbus.get_config()
    if not config:
        raise ValueError("fcitx5 did not return the settings")
    backup = {"config": config.get("values", {})}
    for name, (sub_path, root_key) in SUB_CONFIGS.items():
        try:
            rows = sub_tables.read(dbus, sub_path, root_key)
        except sub_tables.ReadFailed:
            # An empty list in the file would clear this table on the machine it is restored to.
            raise ValueError(f"fcitx5 did not return the {name}") from None
        # A Ngó Sen without the table: the file leaves that table alone when restored.
        if rows is not None:
            backup[name] = rows
    if "macros" in backup and dbus.macro_symbols_scoped():
        backup[MACRO_SYMBOLS_SCOPED] = True
    try:
        kept = ChatShorthand(dbus).kept()
    except CallError:
        raise ValueError(_("Ngó Sen did not give the abbreviations turned off")) from None
    if kept is not None:
        backup["kept_shorthand"] = kept
    if os.path.exists(local_dict_path()):
        with open(local_dict_path(), encoding="utf-8") as f:
            backup["dictionary"] = f.read()
        bundled = set(dictionary.Dictionary(dbus).bundled_words())
        if bundled:
            # For the Windows edition, whose list holds only the words the user added.
            words = dictionary.read_words(local_dict_path())
            backup["dictionary_added"] = [w for w in words if w not in bundled]
    if with_learned:
        data, failed = learned.Learned(dbus).bundle()
        if failed:
            raise ValueError(failed)
        backup["learned"] = data
    backup["meta"] = {
        "version": 1,
        "timestamp": datetime.now().isoformat(),
        "components": [k for k in COMPONENTS if k in backup],
    }
    learned.write_private(path, backup)


def load(path):
    """Reads a backup file; raises OSError or ValueError when it is not one."""
    with open(path, encoding="utf-8-sig") as f:
        try:
            backup = json.load(f)
        except RecursionError:
            raise ValueError("the file is nested too deep") from None
    if windows_backup.is_one(backup):
        backup = windows_backup.translate(backup)
    if not isinstance(backup, dict) or not any(k in backup for k in COMPONENTS):
        raise ValueError("no settings found in the file")
    try:
        # JSON can hold half of a surrogate pair, which neither D-Bus nor a file can.
        json.dumps(backup, ensure_ascii=False).encode("utf-8")
    except UnicodeEncodeError:
        raise ValueError("the file holds text that is not valid Unicode") from None
    # Checked before anything is written, so a damaged file changes nothing.
    if not isinstance(backup.get("config", {}), dict):
        raise ValueError("the settings in the file are damaged")
    for name in SUB_CONFIGS:
        items = backup.get(name, [])
        if not isinstance(items, list) or not all(isinstance(item, dict) for item in items):
            raise ValueError(f"the {name} in the file are damaged")
    scopes = [item["Scope"] for item in backup.get("macros", []) if "Scope" in item]
    if not all(scope in macros.SCOPES for scope in scopes):
        raise ValueError("the macros in the file are damaged")
    if not isinstance(backup.get(MACRO_SYMBOLS_SCOPED, True), bool):
        raise ValueError("the macros in the file are damaged")
    for name in APP_LISTS:
        apps = [item.get("App") for item in backup.get(name, [])]
        if not all(isinstance(app, str) and app.strip() and "\n" not in app for app in apps):
            raise ValueError(f"the {name} in the file are damaged")
    if not isinstance(backup.get("dictionary", ""), str):
        raise ValueError("the dictionary in the file is damaged")
    for name, damaged in (
        ("dictionary_added", "the dictionary in the file is damaged"),
        ("kept_shorthand", _("the chat abbreviations in the file are damaged")),
    ):
        words = backup.get(name, [])
        if not isinstance(words, list) or not all(isinstance(word, str) for word in words):
            raise ValueError(damaged)
    if not all(key.isalpha() for key in backup.get("kept_shorthand", [])):
        raise ValueError(_("the chat abbreviations in the file are damaged"))
    if "learned" in backup:
        backup["learned"] = learned.checked(backup["learned"])
    if "config" in backup:
        backup["config"] = _as_text(backup["config"], "settings")
    for name in SUB_CONFIGS:
        if name in backup:
            backup[name] = [_as_text(item, name) for item in backup[name]]
    return backup


def _as_text(value, name):
    """A value as fcitx5 stores it: text, or a dict of them.

    fcitx5 silently drops anything else, so a hand-edited true or 5 would not be restored.
    """
    if isinstance(value, dict):
        return {str(k): _as_text(v, name) for k, v in value.items()}
    if isinstance(value, bool):
        return "True" if value else "False"
    if isinstance(value, (str, int, float)):
        return str(value)
    if value is None:
        # Restores have always sent null as empty text.
        return ""
    raise ValueError(f"the {name} in the file are damaged")


def _edition(backup):
    meta = backup.get("meta")
    return meta.get("edition") if isinstance(meta, dict) else None


def _has_macro_scopes(backup):
    """Whether the backup was made once macros had scopes. The first backups with scopes had no
    mark, so a scope on any macro tells too."""
    marked = backup.get(MACRO_SYMBOLS_SCOPED) is True
    return marked or any("Scope" in item for item in backup["macros"])


def refusal(dbus, backup):
    """Why the backup cannot be restored now, or empty. A running Ngó Sen from before macros had
    scopes would drop them without a word."""
    if all(macros.scope_of(entry) == macros.SCOPES[0] for entry in backup.get("macros", [])):
        return ""
    table = macros.MacroTable(dbus)
    table.load()
    if table.read_failed:
        return macros.read_failed_text()
    return "" if table.can_save_scopes(backup["macros"]) else macros.older_engine_text()


def apply(dbus, backup):
    """Writes what the backup holds and leaves the rest alone. Returns False if a part failed."""
    ok = True
    if "config" in backup:
        config = {k: v for k, v in backup["config"].items() if k not in SHOWN_MARKS}
        # A backup from Windows leaves out what was never changed there; it is not an older one.
        older = _edition(backup) != windows_backup.EDITION
        # One made before fixing had a switch of its own upgrades as saved settings do.
        if older and "GuessDiacritics" in config and "FixTypos" not in config:
            config["FixTypos"] = config["GuessDiacritics"]
            config["GuessDiacritics"] = "False"
        ok = dbus.set_config(config) and ok
    if "rules" in backup and "switches" not in backup and _edition(backup) != "ibus":
        # A backup from before switches existed: today's switches would override its rules.
        # The IBus edition has no switches of its own, so this machine's stay.
        backup = {**backup, "switches": []}
    for name, (sub_path, root_key) in SUB_CONFIGS.items():
        if name == "macros" and name in backup and not _has_macro_scopes(backup):
            ok = dbus.set_macros_saved_before_scopes(backup[name]) and ok
        elif name in backup:
            ok = dbus.set_sub_config_list(sub_path, root_key, backup[name]) and ok
    if "dictionary" in backup:
        try:
            os.makedirs(os.path.dirname(local_dict_path()), exist_ok=True)
            with open(local_dict_path(), "w", encoding="utf-8") as f:
                f.write(backup["dictionary"])
        except OSError:
            ok = False
    elif backup.get("dictionary_added"):
        ok = _add_words(dbus, backup["dictionary_added"]) and ok
    if "kept_shorthand" in backup:
        ok = ChatShorthand(dbus).keep_only(backup["kept_shorthand"]) and ok
    return dbus.reload_addon_config() and ok


def _add_words(dbus, words):
    """Adds the words the dictionary in use lacks; with none to add, no file of the user's own
    is made, as it would hide later updates to the packaged one."""
    mine = dictionary.Dictionary(dbus)
    if mine.load() is not None or not (mine.words or mine.path == local_dict_path()):
        # A file of only these words would stand in for the whole dictionary.
        return False
    known = set(mine.words)
    missing = [word for word in words if word not in known]
    try:
        if missing:
            dictionary.write_words(local_dict_path(), mine.words + missing)
    except OSError:
        return False
    return True


def _held_retired(backup):
    config = backup.get("config", {})
    return any(backup.get(name) for name in RETIRED_TABLES) or any(
        config.get(key) == "True" for key in RETIRED_SWITCHES
    )


def restored_line(path, backup):
    """What the window says once a backup is restored."""
    name = os.path.basename(path)
    if _edition(backup) != windows_backup.EDITION:
        line = _("Restored from {}.").format(name)
        if _held_retired(backup):
            line += " " + _(
                "Settings of features this version no longer has, such as emoji suggestions,"
                " were left out."
            )
        return line
    line = _("Restored from {}, a backup from Windows.").format(name)
    skipped = backup["meta"].get("skipped", 0)
    if skipped:
        line += " " + _("{} of its entries have no place here and were left out.").format(skipped)
    return line


def take_in_learned(dbus, backup):
    """(whether it went well, a line saying so or why not) for what Đoán dấu learned in the
    backup; None when it holds none. Undo does not take it back out."""
    if "learned" not in backup:
        return None
    return learned.Learned(dbus).take_in(backup["learned"])


def learned_note(dbus, backup):
    """A line on what became of the learned words in a backup, said apart since Undo leaves
    them; empty when it holds none."""
    taken = take_in_learned(dbus, backup)
    if taken is None:
        return ""
    done, line = taken
    if not done:
        return line
    if learned.phrases(backup["learned"]["dictionary"]):
        return _("Learned words added; Undo leaves them.")
    return _("Added to Your words; Undo leaves them there.")
