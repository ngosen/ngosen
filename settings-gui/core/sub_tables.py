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
    (
        "app_switches",
        "teencode_apps",
        "vim_apps",
        "latex_apps",
        "input_method_apps",
        "charset_apps",
    )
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


def replace_rows(dbus, path, root_key, apps, same_app, row=None):
    """Puts row, or nothing, in place of every row of the apps on a per-app table, in one save.

    Returns (saved, undo). saved is False when fcitx5 could not be read or did not save. undo is None
    when the table already was that way; otherwise it puts the rows back and returns (worked,
    kept): kept names the apps left as they are because the keyboard gave them a value again since.
    same_app names the app a name belongs to: the apps are one app, and a value set again under any
    name of it keeps it as it is.
    """
    try:
        before = read(dbus, path, root_key)
    except ReadFailed:
        return False, None
    if before is None and row is not None:
        # fcitx5 drops what is written to a table the running Ngó Sen does not have.
        return False, None
    before = _named(before or [])
    removed = [(i, row) for i, row in enumerate(before) if row.get("App", "") in apps]
    if [r for _i, r in removed] == ([] if row is None else [row]):
        return True, None
    kept = [r for r in before if r.get("App", "") not in apps]
    if row is not None:
        kept.append(row)
    if not dbus.set_sub_config_list(path, root_key, kept):
        return False, None
    ids = {same_app(app) for app in apps}

    def of_app(rows):
        return [r for r in rows if same_app(r.get("App", "")) in ids]

    # Rows of the app after this save: any other set of them was changed again since.
    left = of_app(kept)

    def undo():
        try:
            current = read(dbus, path, root_key)
        except ReadFailed:
            return False, []
        # fcitx5 drops what is written to a table the running Ngó Sen does not have.
        if current is None:
            return False, []
        current = _named(current)
        mine = of_app(current)
        again = set(apps_in(r for r in mine if r not in left))
        if not again and any(r not in mine for r in left):
            again = set(apps_in(left))
        keep = set(apps) if again else set()
        rows = [r for r in current if again or r != row]
        # Back where each was, in order, so the first of two rows for an app still comes first.
        for i, old in removed:
            if old.get("App") not in keep:
                rows.insert(min(i, len(rows)), old)
        ok = rows == current or dbus.set_sub_config_list(path, root_key, rows)
        return ok, sorted(again)

    return True, undo


def _named(rows):
    # The engine lists the mode of an open window without a name as ctx_<address>. Writing one back
    # would hand that mode to whichever window gets the address next.
    return [row for row in rows if not row.get("App", "").startswith("ctx_")]
