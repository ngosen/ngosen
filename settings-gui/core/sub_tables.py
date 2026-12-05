# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reading fcitx5's tables so that a failed read is never mistaken for an empty table."""

from core.ngosen_call import CallError

# What fcitx5 answers for a table the running Ngó Sen does not have, and also when the addon did
# not load at all.
NO_SUCH_TABLE = ("org.freedesktop.DBus.Error.Failed", "Failed to get addon config.")

# Tables a Ngó Sen older than the window may lack; the others came with the addon itself.
MAY_BE_ABSENT = frozenset(
    ("app_switches", "emoji_words", "emoji_apps", "teencode_apps", "suggest_apps")
)


class ReadFailed(Exception):
    """fcitx5 did not give the table, so writing it back would replace what the user has."""


def read(dbus, path, root_key):
    """The table's rows, or None when the running Ngó Sen has no such table.

    Raises ReadFailed for any other error, so that an fcitx5 answering differently blocks a write
    instead of wiping a table.
    """
    try:
        return dbus.read_sub_config_list(path, root_key)
    except CallError as e:
        absent = (e.name, e.message) == NO_SUCH_TABLE and path in MAY_BE_ABSENT
        # The addon's own settings answer only when the addon loaded.
        if absent and dbus.get_config():
            return None
        raise ReadFailed(path) from e


def apps_in(rows):
    return [app for app in (row.get("App", "") for row in rows) if app]


def remove_apps(dbus, path, apps):
    """Takes apps off a per-app list in one save.

    Returns (saved, undo). saved is False when fcitx5 could not be read or did not save. undo puts
    back the apps that were on the list, and is None when none were; it returns whether it worked.
    """
    try:
        before = read(dbus, path, "Apps")
    except ReadFailed:
        return False, None
    removed = [(i, row) for i, row in enumerate(before or []) if row.get("App", "") in apps]
    if not removed:
        return True, None
    kept = [row for row in before if row.get("App", "") not in apps]
    if not dbus.set_sub_config_list(path, "Apps", kept):
        return False, None

    def undo():
        try:
            current = read(dbus, path, "Apps")
        except ReadFailed:
            return False
        # fcitx5 drops what is written to a table the running Ngó Sen does not have.
        if current is None:
            return False
        rows = list(current)
        # Back where each was, unless the keyboard turned it on again since.
        for i, row in removed:
            if row.get("App") not in apps_in(rows):
                rows.insert(min(i, len(rows)), row)
        return rows == current or dbus.set_sub_config_list(path, "Apps", rows)

    return True, undo
