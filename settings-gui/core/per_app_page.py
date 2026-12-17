# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the per-app page shows and does, shared by the Qt and GTK windows."""

import os

from i18n import _

from core import per_app, sub_tables
from core.app_list import menu_key
from core.per_app import EMOJI, LANGUAGE, LATEX, MODE, SUGGEST, TEENCODE, VIM

ORDER = (MODE, LANGUAGE, EMOJI, TEENCODE, SUGGEST, VIM, LATEX)


def _titles():
    return {
        MODE: _("Mode"),
        LANGUAGE: _("Language by the switch key"),
        EMOJI: _("Emoji suggestions"),
        TEENCODE: _("Teencode"),
        SUGGEST: _("Word suggestions"),
        VIM: _("Vim mode"),
        LATEX: _("LaTeX symbols"),
    }


def _value_text(table, value):
    if table == MODE:
        return {"Sen": _("Sen"), "Preedit": _("Preedit")}.get(value, _("OFF"))
    if table == LANGUAGE:
        return _("Vietnamese") if value else _("English")
    return _("On")


class Item:
    """One thing an app has of its own, as a line of the page."""

    def __init__(self, table, app):
        self.table = table
        self.app = app
        # Stays the same when the other spelling of the app comes or goes.
        self.key = per_app.bare_name(app.name)
        self.title = _titles()[table]
        shown = app.shown(table)
        if shown[0][0] is None:
            self.value = _value_text(table, shown[0][1])
        else:
            # The engine matches one way, so each spelling says what it gets.
            self.value = ", ".join(f"{_value_text(table, v)} ({name})" for name, v in shown)
        # Vim mode and LaTeX symbols live in files the engine owns, so the window only shows them.
        self.removable = table not in (VIM, LATEX)

    @property
    def button(self):
        return {MODE: _("Remove own mode"), LANGUAGE: _("Forget")}.get(self.table, _("Turn off"))

    @property
    def accessible_name(self):
        """What a screen reader says for the button: action, thing and app."""
        # Each starts with the button's own words, so voice control finds it by them.
        names = {
            MODE: _("Remove own mode of {}"),
            LANGUAGE: _("Forget the language of {}"),
            EMOJI: _("Turn off emoji in {}"),
            TEENCODE: _("Turn off teencode in {}"),
            SUGGEST: _("Turn off word suggestions in {}"),
        }
        return names[self.table].format(self.app.name)


class PerAppList:
    """The apps that have something of their own, read from fcitx5 and the Vim file."""

    def __init__(self, dbus, config_dir=None):
        self.dbus = dbus
        self.config_dir = (
            config_dir or os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
        )
        self.found = None
        self.each_app = False
        # Whether the last current() could not read what it needed to decide.
        self.read_failed = False

    def load(self, values=None):
        """Reads again; False when fcitx5 could not be read. values are the saved settings."""
        if values is not None:
            # Without ToggleScope the engine remembers the language per app.
            self.each_app = values.get("ToggleScope", "Each app") == "Each app"
        try:
            self.found = per_app.read(self.dbus, self.config_dir)
        except sub_tables.ReadFailed:
            self.found = None
            return False
        return True

    def apps(self):
        """Each app with its items, in the order of ORDER; an app with none is left out."""
        result = []
        for app in self.found.apps if self.found else []:
            # The engine reads the remembered languages only when the switch is per app.
            tables = [t for t in ORDER if t in app.values and (t != LANGUAGE or self.each_app)]
            if tables:
                result.append((app, [Item(t, app) for t in tables]))
        return result

    def current(self, key, table):
        """The item as fcitx5 holds it now, or None when it is gone or cannot be read.

        A button reads again when clicked: the keyboard may have changed the app since the page drew.
        """
        values = (self.dbus.get_config() or {}).get("values")
        # Without a fresh read of the switch, a language may already be hidden by All apps.
        self.read_failed = not self.load(values) or (table == LANGUAGE and values is None)
        if self.read_failed:
            return None
        if table == LANGUAGE and not self.each_app:
            return None
        app = next((a for a in self.found.apps if per_app.bare_name(a.name) == key), None)
        if app is None or table not in app.values:
            return None
        return Item(table, app)

    def needs_confirm(self, item):
        """Whether removing the item empties the language table, which the engine reads as reset."""
        return item.table == LANGUAGE and self.found.empties(LANGUAGE, item.app)

    def remove(self, item):
        """Takes the item off fcitx5; returns (message, error, undo).

        undo is None when nothing can be taken back. It returns True when everything came back, a
        message when the keyboard had set part of it again, or False when it could not write.
        """
        saved, undo = per_app.remove(self.dbus, item.table, item.app)
        name = item.app.name
        if not saved:
            return _("Could not save. Check that fcitx5 is running."), True, None
        messages = {
            MODE: _("{} has no mode of its own now."),
            LANGUAGE: _("The switch key forgot the language of {}."),
            EMOJI: _("Emoji are off in {}."),
            TEENCODE: _("Teencode is off in {}."),
            SUGGEST: _("Word suggestions are off in {}."),
        }
        self.load()
        if undo is None:
            return messages[item.table].format(name), False, None

        def take_back():
            done, kept = undo()
            self.load()
            if done and kept:
                return _("Not put back in {}: it was set again from the keyboard.").format(name)
            return done

        return messages[item.table].format(name), False, take_back


def apps_on_text(apps):
    """The line that stands in for a per-app list: the apps by name, or how many when many."""
    # foo and foo.desktop are one app, as on the Per app page.
    spellings = {}
    for app in apps:
        spellings.setdefault(per_app.bare_name(app), set()).add(app)
    names = [
        bare if bare in found or len(found) != 1 else per_app.program_name(next(iter(found)))
        for bare, found in spellings.items()
    ]
    if not names:
        return _("Not on in any app.")
    if len(names) <= 3:
        return _("On in {}").format(", ".join(names))
    return _("On in {} apps").format(len(names))


def empty_text(values):
    """What the page says when no app has anything of its own (values: the saved settings)."""
    menu = menu_key((values or {}).get("ModeMenuKey"))
    if not menu:
        return _(
            "No app has anything of its own yet. Set a mode menu key on the Modes page, then press"
            " it in an app while typing Vietnamese to give that app its own mode or turn Emoji,"
            " Teencode or word suggestions on there."
        )
    return _(
        "No app has anything of its own yet. In the app you are typing in, press {} while typing"
        " Vietnamese to give it its own mode or turn Emoji, Teencode or word suggestions on there."
    ).format(menu)


def description(each_app):
    """The text above the list."""
    text = _(
        "What each app has of its own, set from the mode menu in that app. To add an app, do it"
        " there."
    )
    if each_app:
        text += " " + _(
            "An app without its own mode still gets the language the switch key remembered for it."
        )
    return text


def read_failed_text():
    return _("Could not read what each app has of its own. Check that fcitx5 is running.")
