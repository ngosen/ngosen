# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the per-app page shows and does, shared by the Qt and GTK windows."""

import os
import re
from collections import Counter
from dataclasses import dataclass, field

from i18n import N_, _

from core import page_status, per_app, sub_tables
from core.app_list import menu_key
from core.app_names import AppNames
from core.brand import APP_ID
from core.catalog import offered_values
from core.ngosen_call import CallError
from core.per_app import CHARSET, LANGUAGE, LATEX, METHOD, MODE, TEENCODE, VIM, bare_name

# As the engine writes them; a mode of its own is left out for an app like the others.
MODE_NUMBERS = {"Sen": "2", "Preedit": "5", "Off": "0"}
LIKE_OTHERS = ""
# The two spellings of an app hold different values; shown, but never offered.
MIXED = "mixed"
# Settings an app can have a value of its own for, with their names there.
CHOICES = {METHOD: ("InputMethod", N_("Input Method")), CHARSET: ("OutputCharset", N_("Charset"))}
SWITCHES = {
    TEENCODE: (N_("Teencode"), N_("Keeps words like zậy, đag and nhữg.")),
    VIM: (N_("Vim mode"), N_("Commands after Esc go through as typed.")),
    LATEX: (N_("LaTeX symbols"), N_("\\alpha gives α.")),
}
# This window, by the names it can have. Every Python app is python3 to some toolkits, so a mode
# picked under that name would reach apps the user did not mean.
NOT_OFFERED = re.compile(rf"{re.escape(APP_ID)}|fcitx5-ngosen-settings|main\.py|python[\d.]*", re.I)


def offered_key(app):
    """The key an app's settings are listed under; empty when it cannot have its own."""
    key = bare_name(app)
    return "" if NOT_OFFERED.fullmatch(key) else key


@dataclass
class Switch:
    table: str
    title: str
    hint: str
    on: bool
    shown: bool = True
    # Why it does nothing now; empty when it can be changed.
    locked: str = ""


@dataclass
class Choice:
    table: str
    value: str
    # Every choice as (value, text), the one held now included.
    options: list
    hint: str
    shown: bool = True
    # Why it does nothing now; empty when it can be changed.
    locked: str = ""


@dataclass
class Row:
    """One app: a line of the page and what opens under it."""

    # Stays the same when the other spelling of the app comes or goes.
    key: str
    name: str
    ident: str
    summary: str
    mode: str
    # Every choice as (value, text), the one held now included.
    modes: list
    mode_hint: str
    choices: list = field(default_factory=list)
    switches: list = field(default_factory=list)
    # The language the switch key left, as shown; empty when none is remembered.
    language: str = ""
    # False when the Ngó Sen running cannot save part of what the app has.
    removable: bool = True


@dataclass
class Offer:
    """What "Add app…" lists: (key, name, already on the page) per app, and what to say below."""

    apps: list
    note: str
    # The note sends the user to the Check my machine page.
    open_check: bool = False


class PerAppList:
    """The apps that have something of their own, and every change the page makes to them."""

    def __init__(self, dbus, config_dir=None, names=None, env=os.environ):
        self.dbus = dbus
        self.config_dir = (
            config_dir or os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config")
        )
        self.names = names or AppNames()
        self.env = env
        self.found = None
        self.values = {}
        # What fcitx5 offers for each setting, by its key.
        self.enums = {}
        # Added or changed here: an app put back to be like the others stays in sight.
        self._kept = set()

    @property
    def each_app(self):
        # Without ToggleScope the engine remembers the language per app.
        return self.values.get("ToggleScope", "Each app") == "Each app"

    @property
    def older(self):
        """The Ngó Sen running is from before this page could add apps."""
        return self.found is not None and VIM in self.found.absent

    def load(self):
        """Reads again; False when fcitx5 could not be read."""
        self.found = None
        config = self.dbus.get_config() or {}
        values = config.get("values")
        if not values:
            return False
        self.values = values
        self.enums = {
            item[0]: item[4].get("Enum", {})
            for group in config.get("metadata", [])
            for item in group[1]
            if item[0] in dict(CHOICES.values())
        }
        try:
            self.found = per_app.read(self.dbus, self.config_dir)
        except sub_tables.ReadFailed:
            return False
        return True

    def rows(self):
        shown = {}
        for app in self.found.apps if self.found else []:
            # The engine reads the remembered languages only when the switch is per app.
            if any(table != LANGUAGE or self.each_app for table in app.values):
                shown[bare_name(app.name)] = app
        for key in self._kept if self.found else ():
            shown.setdefault(key, self._app(key))
        names = self._names_of(shown)
        rows = [self._row(key, app, names[key]) for key, app in shown.items()]
        return sorted(rows, key=lambda r: (r.name.casefold(), r.key))

    def _names_of(self, keys):
        """Each key's app name, followed by the key where several have the same name."""
        names = {key: self.names.name(key) for key in keys}
        count = Counter(names.values())
        return {k: name if count[name] == 1 else f"{name} ({k})" for k, name in names.items()}

    def _app(self, key):
        known = (a for a in self.found.apps if bare_name(a.name) == key)
        return next(known, None) or per_app.App(key)

    def _row(self, key, app, name):
        off = _("Start in English") if self.each_app else _("No Vietnamese")
        texts = {"Sen": _("Sen"), "Preedit": _("Preedit"), "Off": off}
        mode, modes, mode_text = _held(app.shown(MODE), texts, _("Like other apps"))
        silent = mode == "Off" and not self.each_app
        choices = [self._choice(table, app, silent) for table in CHOICES]
        switches = [self._switch(table, app, silent) for table in SWITCHES]
        spoken = app.shown(LANGUAGE) if self.each_app else []
        language = _values_text(
            [(name, _("Vietnamese") if on else _("English")) for name, on in spoken]
        )
        parts = [mode_text]
        parts += [
            dict(c.options)[c.value] for c in choices if c.value != LIKE_OTHERS and not silent
        ]
        parts += [s.title for s in switches if s.on and not silent]
        if language:
            parts.append(_("Remembered: {}").format(language))
        return Row(
            key=key,
            name=name,
            ident=app.name,
            summary=" · ".join(filter(None, parts)) or _("Like other apps"),
            mode=mode,
            modes=modes,
            mode_hint=_("The switch key can still turn Vietnamese on there.")
            if mode == "Off" and self.each_app
            else "",
            choices=choices,
            switches=switches,
            language=language,
            removable=not any(table in self.found.absent for table in app.values),
        )

    def _choice(self, table, app, silent):
        key, _name = CHOICES[table]
        saved = self.values.get(key, "")
        own = app.shown(table)
        held = {value for _spelling, value in own}
        texts = {}
        for current in ("", *sorted(held)):
            texts.update((v, _(v)) for v in offered_values(key, self.enums.get(key, {}), current))
        # The engine leaves out a value it does not know.
        own = [(spelling, value) for spelling, value in own if value in texts]
        like = _("Like other apps ({})").format(_(saved))
        value, options, _text = _held(own, texts, like)
        hint = ""
        if table == METHOD and value == "Custom" and not self._has_custom_keys():
            hint = page_status.custom_without_keys_text()
        locked = _("Nothing to do while the app types no Vietnamese.") if silent else ""
        return Choice(table, value, options, hint, table not in self.found.absent, locked)

    def _has_custom_keys(self):
        on = str(self.values.get("EnableCustomKeymap")).lower() == "true"
        return on and bool(self.dbus.get_sub_config_list("custom_keymap", "CustomKeymap"))

    def _types_unicode(self, app):
        """Whether the app types Unicode under a name it has."""
        shared = self.values.get("OutputCharset", "Unicode")
        known = self.enums.get("OutputCharset", {}).values()
        charsets = [value if value in known else shared for _name, value in app.shown(CHARSET)]
        return "Unicode" in (charsets or [shared])

    def _types_bian(self, app):
        """Whether every name the app has types BiAn."""
        shared = self.values.get("InputMethod")
        methods = [value or shared for _name, value in app.shown(METHOD)]
        return set(methods or [shared]) == {"BiAn"}

    def _switch(self, table, app, silent):
        title, hint = SWITCHES[table]
        locked = ""
        if silent:
            locked = _("Nothing to do while the app types no Vietnamese.")
        elif table == TEENCODE and str(self.values.get("AutoNonVnRestore")).lower() == "false":
            locked = _("Not needed while Auto Restore Invalid Words is off.")
        elif table == TEENCODE and self._types_bian(app):
            locked = _("Not in use with BiAn yet.")
        elif table == LATEX and not self._types_unicode(app):
            locked = _("Works only with the Unicode charset.")
        return Switch(
            table, _(title), _(hint), table in app.values, table not in self.found.absent, locked
        )

    def offer(self):
        """The apps open now or used since fcitx5 started, this window left out."""
        try:
            opened = [str(app) for app in self.dbus.call_ngosen("OpenApps")]
        except CallError:
            opened = []
        listed = {row.key for row in self.rows()}
        keys = [key for key in dict.fromkeys(map(offered_key, opened)) if key]
        names = self._names_of({*keys, *listed})
        apps = [(key, names[key], key in listed) for key in keys]
        if not apps and "GNOME" in self.env.get("XDG_CURRENT_DESKTOP", "").split(":"):
            note = _(
                "GNOME has not told Ngó Sen which app you type in. Check my machine says how to"
                " turn that on."
            )
            return Offer([], note, open_check=True)
        note = _("App not here? Open it, click where you type, then come back.")
        return Offer(apps, note)

    def add(self, key):
        """Puts the app on the page; nothing is saved until something is changed for it."""
        self._kept.add(key)

    def set_mode(self, key, mode):
        """Returns (message, error, undo), as every change here does.

        undo is None when nothing can be taken back. It returns True when everything came back, a
        message when the keyboard had set part of it again, or False when it could not write.
        """
        value = {"Mode": MODE_NUMBERS[mode]} if mode in MODE_NUMBERS else None
        writes = [(MODE, value)]
        # A remembered language would win over the mode just picked, as in the mode menu.
        if self.load() and self.each_app:
            writes.append((LANGUAGE, None))
        return self._change(key, writes)

    def set_choice(self, key, table, value):
        """Gives the app a value of its own, or LIKE_OTHERS to follow the setting."""
        self.load()
        return self._change(key, [(table, {"Value": value} if value != LIKE_OTHERS else None)])

    def set_switch(self, key, table, on):
        self.load()
        return self._change(key, [(table, {} if on else None)])

    def forget_language(self, key):
        self.load()
        return self._change(key, [(LANGUAGE, None)])

    def empties_languages(self, key, removing=False):
        """Whether forgetting the app's language empties the table, which the engine reads as reset.

        Picking a mode and removing the app forget it too. Undo cannot bring back what a reset takes.
        """
        # Removing takes a remembered language off even while the switch is for all apps.
        if not self.load() or not (removing or self.each_app):
            return False
        app = self._app(key)
        return LANGUAGE in app.values and self.found.empties(LANGUAGE, app)

    def remove(self, key):
        """Makes the app like the others and takes it off the page."""
        self.load()
        # The language goes last: emptying its table resets more than putting it back restores.
        tables = [table for table in per_app.TABLES if table != LANGUAGE] + [LANGUAGE]
        return self._change(key, [(table, None) for table in tables], gone=True)

    def _change(self, key, writes, gone=False):
        if self.found is None:
            return read_failed_text(), True, None
        app = self._app(key)
        undos = []
        # What the mode is after the writes so far, kept apart from reads that may fail.
        mode = app.values.get(MODE)
        for table, value in writes:
            if value is None and table not in app.values:
                continue
            saved, undo = per_app.replace(self.dbus, table, app, value)
            if undo is not None:
                undos.append((table, undo))
                if table == MODE:
                    mode = value and {bare_name(app.name): per_app.mode_of(value["Mode"])}
            if not saved:
                # All of it or nothing: half a change would not be what the message says.
                back = self._take_back(key, key, undos, mode)
                text = _("Could not save. Check that fcitx5 is running.")
                return text, True, None if back() else back
        was_kept = key in self._kept
        name = next((r.name for r in self.rows() if r.key == key), key)
        (self._kept.discard if gone else self._kept.add)(key)
        self.load()
        if gone:
            message = _("{} is like other apps now.").format(name)
        else:
            summary = next((r.summary for r in self.rows() if r.key == key), "")
            message = _("Saved for {app}: {summary}.").format(app=name, summary=summary)
        if gone and was_kept:
            undos.append((None, lambda: (self._kept.add(key) is None, [])))
        return message, False, self._take_back(key, name, undos, mode) if undos else None

    def _take_back(self, key, name, undos, mode):
        """An undo of several writes; run again, it retries only those that failed."""
        left = list(undos)
        again = []

        def take_back():
            nonlocal mode
            if not self.load():
                return False
            # An old language put back would win over a mode picked from the keyboard since.
            if self._app(key).values.get(MODE) != mode:
                again.extend(table for table, _undo in left if table == LANGUAGE)
                left[:] = [(table, undo) for table, undo in left if table != LANGUAGE]
            for table, undo in reversed(left[:]):
                done, set_again = undo()
                again.extend(set_again)
                if done:
                    left.remove((table, undo))
            if self.load():
                mode = self._app(key).values.get(MODE)
            if not left and again:
                return _("Not all put back in {}: it was set again from the keyboard.").format(name)
            return not left

        return take_back


def _held(own, texts, like_others):
    """(value, options, text) of a choice: own is App.shown's pairs, texts each value's name."""
    options = [(LIKE_OTHERS, like_others), *texts.items()]
    if not own:
        return LIKE_OTHERS, options, ""
    text = _values_text([(name, texts[value]) for name, value in own])
    if len({value for _name, value in own}) == 1:
        return own[0][1], options, text
    return MIXED, [*options, (MIXED, text)], text


def _values_text(held):
    """The one value of (spelling, text) pairs, or each with its spelling when they differ."""
    if len({text for _name, text in held}) > 1:
        return ", ".join(f"{text} ({name})" for name, text in held)
    return held[0][1] if held else ""


def empty_text(values):
    """What the page says when no app has anything of its own (values: the saved settings)."""
    menu = menu_key((values or {}).get("ModeMenuKey"))
    if not menu:
        return _("No app has anything of its own yet. Choose “Add app…” to set one up.")
    return _(
        "No app has anything of its own yet. Choose “Add app…”, or press {} in an app while typing"
        " Vietnamese."
    ).format(menu)


def search_text():
    """What the page is also found by: the switches the Advanced page had for these."""
    return _("Show Teencode, Vim mode, LaTeX symbols")


def description():
    return _("Apps not listed here use the common settings. A change takes effect at once.")


def older_text():
    return _(
        "The Ngó Sen running is older than this window. Restart the computer to add apps here;"
        " until then, use the mode menu in each app."
    )


def read_failed_text():
    return _("Could not read what each app has of its own. Check that fcitx5 is running.")
