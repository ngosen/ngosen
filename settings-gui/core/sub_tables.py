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
    saved, undo = remove_rows(dbus, path, "Apps", apps)
    return saved, undo and (lambda: undo()[0])


def remove_rows(dbus, path, root_key, apps, same_app=None):
    """Takes every row of the apps off a per-app table in one save.

    Returns (saved, undo) as remove_apps, except that undo returns (worked, kept): kept names the
    apps left as they are because the keyboard gave them a value again since. With same_app, a
    function naming the app a name belongs to, apps are one app, and a value set again under any
    name of it keeps it as it is.
    """
    try:
        before = read(dbus, path, root_key)
    except ReadFailed:
        return False, None
    before = _named(before or [])
    removed = [(i, row) for i, row in enumerate(before) if row.get("App", "") in apps]
    if not removed:
        return True, None
    kept = [row for row in before if row.get("App", "") not in apps]
    if not dbus.set_sub_config_list(path, root_key, kept):
        return False, None
    ids = {same_app(app) for app in apps} if same_app else set()
    # Rows of the app that the removal left: only a row not among them was set again since.
    left = [row for row in kept if same_app and same_app(row.get("App", "")) in ids]

    def undo():
        try:
            current = read(dbus, path, root_key)
        except ReadFailed:
            return False, []
        # fcitx5 drops what is written to a table the running Ngó Sen does not have.
        if current is None:
            return False, []
        current = _named(current)
        if same_app is None:
            again = set(apps_in(current)) & set(apps)
            keep = again
        else:
            mine = [r for r in current if same_app(r.get("App", "")) in ids and r not in left]
            again = set(apps_in(mine))
            keep = set(apps) if again else set()
        rows = list(current)
        # Back where each was, in order, so the first of two rows for an app still comes first.
        for i, row in removed:
            if row.get("App") not in keep:
                rows.insert(min(i, len(rows)), row)
        ok = rows == current or dbus.set_sub_config_list(path, root_key, rows)
        return ok, sorted(again)

    return True, undo


def _named(rows):
    # The engine lists the mode of an open window without a name as ctx_<address>. Writing one back
    # would hand that mode to whichever window gets the address next.
    return [row for row in rows if not row.get("App", "").startswith("ctx_")]
