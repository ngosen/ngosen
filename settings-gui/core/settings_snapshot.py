# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Everything a change in the settings window can touch, so one save can be undone."""

import os

from core import sub_tables
from core.chat_shorthand import ChatShorthand
from core.ngosen_call import CallError

SUB_CONFIGS = (
    ("app_rules", "Rules"),
    ("app_switches", "Switches"),
    ("ngosen-macro", "Macro"),
    ("custom_keymap", "CustomKeymap"),
    ("teencode_apps", "Apps"),
    ("vim_apps", "Apps"),
    ("latex_apps", "Apps"),
    ("input_method_apps", "Apps"),
    ("charset_apps", "Apps"),
)

# What changes outside Save: the mode menu and the switch key write some, the per-app page all.
PER_APP_TABLES = (
    "app_rules",
    "app_switches",
    "teencode_apps",
    "vim_apps",
    "latex_apps",
    "input_method_apps",
    "charset_apps",
)

# fcitx5 sets these once it told the user something; putting back an older value would tell again.
SHOWN_MARKS = ("LearningAnnounced", "ChatShorthandAnnounced")


def local_dict_path():
    xdg_data_home = os.environ.get("XDG_DATA_HOME", os.path.expanduser("~/.local/share"))
    return os.path.join(xdg_data_home, "fcitx5/ngosen/vietnamese.cm.dict")


def take(dbus, with_kept=False):
    """Returns the saved settings, or None when fcitx5 cannot be read.

    A table the running Ngó Sen does not have is left out. with_kept takes the chat abbreviations
    turned off too, for a write that replaces them: their switches save on their own, so undoing any
    other change must leave them.
    """
    config = dbus.get_config()
    if not config:
        return None
    snapshot = {"config": config.get("values", {})}
    for path, root_key in SUB_CONFIGS:
        try:
            rows = sub_tables.read(dbus, path, root_key)
        except sub_tables.ReadFailed:
            return None
        if rows is not None:
            snapshot[path] = rows
    if with_kept:
        try:
            kept = ChatShorthand(dbus).kept()
        except CallError:
            return None
        if kept is not None:
            snapshot["kept_shorthand"] = kept
    # Bytes, so a file that is not UTF-8 is put back as it was instead of stopping the window.
    try:
        with open(local_dict_path(), "rb") as f:
            snapshot["dictionary"] = f.read()
    except FileNotFoundError:
        snapshot["dictionary"] = None
    except OSError:
        return None
    return snapshot


def without_untouched_apps(dbus, before):
    """before, less the per-app tables the write since then left alone.

    The mode menu changes those while the window is open, and undoing the write must not undo that.
    """
    if before is None:
        return None
    kept = dict(before)
    for path in PER_APP_TABLES:
        try:
            if path in kept and sub_tables.read(dbus, path, dict(SUB_CONFIGS)[path]) == kept[path]:
                del kept[path]
        except sub_tables.ReadFailed:
            pass
    return kept


def restore(dbus, snapshot):
    config = {k: v for k, v in snapshot["config"].items() if k not in SHOWN_MARKS}
    ok = dbus.set_config(config)
    for path, root_key in SUB_CONFIGS:
        if path in snapshot:
            ok = _put_back(dbus, path, root_key, snapshot[path]) and ok
    if "kept_shorthand" in snapshot:
        ok = ChatShorthand(dbus).keep_only(snapshot["kept_shorthand"]) and ok
    dict_path = local_dict_path()
    try:
        if snapshot["dictionary"] is None:
            if os.path.exists(dict_path):
                os.remove(dict_path)
        else:
            os.makedirs(os.path.dirname(dict_path), exist_ok=True)
            with open(dict_path, "wb") as f:
                f.write(snapshot["dictionary"])
    except OSError:
        ok = False
    # SetConfig does not make the addon read the dictionary again.
    return dbus.reload_addon_config() and ok


def _put_back(dbus, path, root_key, rows):
    try:
        current = sub_tables.read(dbus, path, root_key)
    except sub_tables.ReadFailed:
        return dbus.set_sub_config_list(path, root_key, rows)
    if current is None:
        # The running Ngó Sen has no such table, and fcitx5 drops what is written to it.
        return False
    # Writing an unchanged app_switches still makes fcitx5 forget windows of unnamed apps.
    return current == rows or dbus.set_sub_config_list(path, root_key, rows)
