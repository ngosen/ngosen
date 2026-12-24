# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What each app has of its own: a mode, an input method, a charset, the language the switch key
left, Teencode, Vim mode and LaTeX symbols, read the way the engine reads them."""

import os
from dataclasses import dataclass, field

from core import sub_tables

MODE = "app_rules"
LANGUAGE = "app_switches"
TEENCODE = "teencode_apps"
VIM = "vim_apps"
LATEX = "latex_apps"
METHOD = "input_method_apps"
CHARSET = "charset_apps"
TABLES = {
    MODE: "Rules",
    METHOD: "Apps",
    CHARSET: "Apps",
    LANGUAGE: "Switches",
    TEENCODE: "Apps",
    VIM: "Apps",
    LATEX: "Apps",
}
# Where a Ngó Sen without these tables keeps the same lists.
APP_FILES = {VIM: "ngosen-vim-apps.conf", LATEX: "ngosen-latex-apps.conf"}

SUFFIX = ".desktop"


def program_name(app):
    """The name without IBus's "<toolkit>-im:" prefix, which rules saved for IBus clients may carry."""
    prefix, colon, program = app.partition(":")
    return program if colon and prefix.endswith("-im") else app


def bare_name(app):
    """The name without ".desktop", which the engine also tries for a window reporting it."""
    app = program_name(app)
    return app[: -len(SUFFIX)] if app.endswith(SUFFIX) and len(app) > len(SUFFIX) else app


def mode_of(value):
    """The mode the engine reads from a rule's number; numbers it no longer knows are Off."""
    try:
        number = int(str(value).strip())
    except ValueError:
        return "Off"
    if number == 5:
        return "Preedit"
    return "Sen" if number in (1, 2, 3, 4, 6, 8) else "Off"


def _value(table, row):
    if table == MODE:
        return mode_of(row.get("Mode"))
    if table == LANGUAGE:
        return str(row.get("Vietnamese")).lower() == "true"
    if table in (METHOD, CHARSET):
        return str(row.get("Value", ""))
    return True


def _named(app):
    # A ctx_ entry is one open window without a name; the engine never saves it.
    return bool(app) and not app.startswith("ctx_")


@dataclass
class App:
    """One app, under both the name a window reports and that name with ".desktop"."""

    name: str
    # Per table, each spelling and the value the engine takes for it.
    values: dict = field(default_factory=dict)

    @property
    def spellings(self):
        return sorted({s for found in self.values.values() for s in found})

    def shown(self, table):
        """[(spelling, value)] for the table; spelling is None when one value covers the app.

        The bare name also covers windows reporting the ".desktop" one, but not the other way.
        """
        found = self.values.get(table, {})
        # The engine reads a name with IBus's prefix only when the plain one has no row, and the
        # first of several.
        read = {}
        for spelling in sorted(found, key=lambda s: (program_name(s) != s, s)):
            read.setdefault(program_name(spelling), spelling)
        found = {spelling: found[spelling] for spelling in read.values()}
        if not found:
            return []
        bare = bare_name(self.name)
        if len(self.spellings) == 1 or set(found.values()) == {found.get(bare)}:
            return [(None, next(iter(found.values())))]
        return sorted(found.items())


@dataclass
class PerApp:
    apps: list
    # Tables the running Ngó Sen does not have, so nothing can be written to them.
    absent: set
    # Every row as fcitx5 keeps it, for the settings report.
    rows: dict

    def app(self, name):
        return next((a for a in self.apps if a.name == name), None)

    def empties(self, table, app):
        """Whether taking the app off the table leaves it with no rows at all."""
        names = set(app.spellings)
        rows = self.rows.get(table) or []
        # As removal writes them: only ctx_ rows are dropped.
        apps = [row.get("App", "") for row in rows]
        return all(app in names or app.startswith("ctx_") for app in apps)


def read(dbus, config_dir):
    """Everything each app has of its own. Raises sub_tables.ReadFailed when a table cannot be read."""
    rows = {table: sub_tables.read(dbus, table, root) for table, root in TABLES.items()}
    return build(rows, config_dir)


def build(rows, config_dir):
    """PerApp from each table's rows, None for a table the running Ngó Sen lacks."""
    absent = {table for table, found in rows.items() if found is None}
    rows = {
        table: _file_rows(config_dir, APP_FILES[table])
        if table in absent and table in APP_FILES
        else found
        for table, found in rows.items()
    }
    groups = {}
    for table, found in rows.items():
        found = found or []
        # The engine keeps the last rule for an app, but the first row of the other tables.
        for row in reversed(found) if table == MODE else found:
            app = row.get("App", "")
            if _named(app):
                values = groups.setdefault(bare_name(app), {}).setdefault(table, {})
                values.setdefault(app, _value(table, row))
    apps = [App(_title(bare, values), values) for bare, values in groups.items()]
    return PerApp(sorted(apps, key=lambda a: a.name.casefold()), absent, rows)


def _title(bare, values):
    spellings = {s for found in values.values() for s in found}
    return bare if bare in spellings or len(spellings) != 1 else program_name(next(iter(spellings)))


def remove(dbus, table, app):
    return replace(dbus, table, app, None)


def replace(dbus, table, app, value):
    """Gives the app one value on a table in place of every spelling shown for it, or none.

    value holds the row's keys beside "App". Returns as sub_tables.replace_rows. Undo leaves the app
    alone if the keyboard changed it under either spelling, since the engine prefers the exact name
    over the bare one.
    """
    apps, row = set(app.spellings), None
    if value is not None:
        # The bare name also covers windows reporting the ".desktop" one.
        row = {"App": bare_name(app.name), **value}
        apps.add(row["App"])
    return sub_tables.replace_rows(dbus, table, TABLES[table], apps, bare_name, row)


def _file_rows(config_dir, name):
    path = os.path.join(config_dir, "fcitx5", "conf", name)
    try:
        # The engine reads the file as bytes, so one bad line does not hide the others.
        with open(path, encoding="utf-8", errors="replace") as f:
            lines = [line.rstrip("\n") for line in f]
    except OSError:
        return []
    return [{"App": line} for line in lines if line.strip() and not line.startswith("#")]
