# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What each app has of its own: a mode, the language the switch key left, Emoji, Teencode, word
suggestions, Vim mode and LaTeX symbols, read the way the engine reads them."""

import os
from dataclasses import dataclass, field

from core import sub_tables

MODE = "app_rules"
LANGUAGE = "app_switches"
EMOJI = "emoji_apps"
TEENCODE = "teencode_apps"
SUGGEST = "suggest_apps"
TABLES = {MODE: "Rules", LANGUAGE: "Switches", EMOJI: "Apps", TEENCODE: "Apps", SUGGEST: "Apps"}
VIM = "vim"
LATEX = "latex"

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
        if not found:
            return []
        bare = bare_name(self.name)
        if len(self.spellings) == 1 or set(found.values()) == {found.get(bare)}:
            return [(None, next(iter(found.values())))]
        return sorted(found.items())


@dataclass
class PerApp:
    apps: list
    # Tables the running Ngó Sen does not have, so the window has no column for them.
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
    return build(rows, read_vim_apps(config_dir), read_latex_apps(config_dir))


def build(rows, vim_apps, latex_apps=()):
    """PerApp from each table's rows, None for a table the running Ngó Sen lacks."""
    groups = {}
    for table, found in rows.items():
        found = found or []
        # The engine keeps the last rule for an app, but the first language.
        for row in found if table == LANGUAGE else reversed(found):
            app = row.get("App", "")
            if _named(app):
                values = groups.setdefault(bare_name(app), {}).setdefault(table, {})
                values.setdefault(app, _value(table, row))
    for table, listed in ((VIM, vim_apps), (LATEX, latex_apps)):
        for app in listed:
            if _named(app):
                groups.setdefault(bare_name(app), {}).setdefault(table, {})[app] = True
    apps = [App(_title(bare, values), values) for bare, values in groups.items()]
    absent = {table for table, found in rows.items() if found is None}
    return PerApp(sorted(apps, key=lambda a: a.name.casefold()), absent, rows)


def _title(bare, values):
    spellings = {s for found in values.values() for s in found}
    return bare if bare in spellings or len(spellings) != 1 else program_name(next(iter(spellings)))


def remove(dbus, table, app):
    """Takes the app off one table under every spelling shown for it, in one save.

    Returns as sub_tables.remove_rows. Undo leaves the app alone if the keyboard set it again
    under either spelling, since the engine prefers the exact name over the bare one.
    """
    return sub_tables.remove_rows(dbus, table, TABLES[table], set(app.spellings), bare_name)


def read_vim_apps(config_dir):
    """The apps in Vim mode. The window only shows them: the engine owns the file."""
    return _read_app_file(config_dir, "ngosen-vim-apps.conf")


def read_latex_apps(config_dir):
    """The apps with LaTeX symbols on. The window only shows them: the engine owns the file."""
    return _read_app_file(config_dir, "ngosen-latex-apps.conf")


def _read_app_file(config_dir, name):
    path = os.path.join(config_dir, "fcitx5", "conf", name)
    try:
        # The engine reads the file as bytes, so one bad line does not hide the others.
        with open(path, encoding="utf-8", errors="replace") as f:
            return [line.rstrip("\n") for line in f if line.strip() and not line.startswith("#")]
    except OSError:
        return []
