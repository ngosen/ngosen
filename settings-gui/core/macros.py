# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The macro table: short keys the engine expands, and the switches and formats around it."""

from i18n import N_, _

from core import sub_tables

DEFAULTS = {
    "EnableMacro": True,
    "ChatShorthand": False,
    "ChatShorthandInTerminals": False,
    "TimeFormat": "%H:%M",
    "DateFormat": "%d/%m/%Y",
}
# The formats the settings window offers; an empty one leaves the time or date out.
FORMATS = {
    "TimeFormat": ("%H:%M", "%H:%M:%S", "%I:%M %p", "%I:%M:%S %p", ""),
    "DateFormat": ("%d/%m/%Y", "%d/%m/%y", "%m/%d/%Y", "%Y-%m-%d", "%y-%m-%d", ""),
}
# What each format looks like; the empty one is translated.
EXAMPLES = {
    "%H:%M": "15:04 (24h)",
    "%H:%M:%S": "15:04:05 (24h)",
    "%I:%M %p": "03:04 PM",
    "%I:%M:%S %p": "03:04:05 PM",
    "%d/%m/%Y": "dd/MM/yyyy",
    "%d/%m/%y": "dd/MM/yy",
    "%m/%d/%Y": "MM/dd/yyyy",
    "%Y-%m-%d": "yyyy-MM-dd",
    "%y-%m-%d": "yy-MM-dd",
    "": N_("None"),
}


# A key with symbols, as `>=` for ≥ or `g.h` for GitHub, is replaced once typed at a word start, as
# the engine ends a word at each symbol; its letters are the plain keys typed. In macro files a colon
# parts key from text, and a line beginning with # or ; is a comment.
KEY_SYMBOLS = frozenset(",;.\"'!?<>=+-*/\\_~`@#$%^&(){}[]|")


INVALID_KEY = N_(
    "A macro key is either letters and digits, or keyboard symbols such as >= that may mix with plain letters and digits, as in g.h. It has no spaces or colons and cannot begin with # or ;."
)


def is_invalid_key(key):
    if not key:
        return False
    if key.startswith(("#", ";")):
        return True
    if key.isalnum():
        return False
    typed = all(c in KEY_SYMBOLS or (c.isascii() and c.isalnum()) for c in key)
    return not (typed and any(c in KEY_SYMBOLS for c in key))


# The typing a macro expands in; a row without a scope has the first.
SCOPES = ("Both", "Vietnamese", "English")


def scope_of(entry):
    scope = entry.get("Scope")
    return scope if scope in SCOPES else SCOPES[0]


SCOPE_TITLE = N_("Use when")
SCOPE_LABELS = {
    "Both": N_("Both"),
    "Vietnamese": N_("Typing Vietnamese"),
    "English": N_("Typing English"),
}
SCOPE_HINT = N_("“Typing English” is while Vietnamese is turned off.")
# For an install that keeps macros off while Vietnamese is off: the engine then expands only the
# macros set to English.
SCOPE_HINT_KEPT_OFF = N_("On this install “Both” expands only while typing Vietnamese.")


def scope_label(scope):
    return _(SCOPE_LABELS[scope if scope in SCOPES else SCOPES[0]])


def row(key, value, scope=None):
    """A macro row; the scope is written only when it limits the macro."""
    entry = {"Key": key, "Value": value}
    if scope in SCOPES[1:]:
        entry["Scope"] = scope
    return entry


# Characters of a first line shown in a list, so the number of lines after it stays in sight.
SUMMARY_CHARS = 32


def plain_breaks(text):
    return text.replace("\r\n", "\n").replace("\r", "\n")


def has_lines(text):
    return "\n" in plain_breaks(text)


def lines_text(text):
    return _("{} lines").format(plain_breaks(text).count("\n") + 1)


def first_line(text):
    return next((line.strip() for line in plain_breaks(text).split("\n") if line.strip()), "")


def summary(text):
    """A text on one line: whole, or its first line and how many there are."""
    if not has_lines(text):
        return text
    line = first_line(text)
    if len(line) > SUMMARY_CHARS:
        line = line[:SUMMARY_CHARS].rstrip(" ,.") + "…"
    return f"{line} ({lines_text(text)})"


def merge_keys(entries):
    """Keeps one entry per key, ignoring case as the engine does; the last value and scope win."""
    merged = {}
    for entry in entries:
        key = entry["Key"].lower()
        if key in merged:
            entry = row(merged[key]["Key"], entry["Value"], scope_of(entry))
        merged[key] = dict(entry)
    return list(merged.values())


def state(options, entries):
    return {"data": [dict(entry) for entry in entries], **options}


def is_default(options, entries):
    return not entries and options == DEFAULTS


class MacroTable:
    def __init__(self, dbus):
        self.dbus = dbus
        self.options = dict(DEFAULTS)
        self.entries = []
        # Writing back a table that was not read would replace the user's macros.
        self.read_failed = False
        self.expands_both_in_english = True
        # A Ngó Sen from before macros had scopes, still running after an upgrade, saves none.
        self.drops_scopes = False
        self.saved_state = self.state()

    def scope_hint(self):
        if self.drops_scopes:
            return older_engine_text()
        return _(SCOPE_HINT if self.expands_both_in_english else SCOPE_HINT_KEPT_OFF)

    def can_save_scope(self, scope):
        return not self.drops_scopes or scope == SCOPES[0]

    def can_save_scopes(self, entries):
        return all(self.can_save_scope(scope_of(entry)) for entry in entries)

    def is_outdated(self):
        """Whether reading again would show more: the table was unreadable, or fcitx5 was restarted
        into a Ngó Sen that keeps scopes."""
        return self.read_failed or (self.drops_scopes and self.dbus.macro_symbols_scoped())

    def load(self):
        config_data = self.dbus.get_config()
        if config_data:
            values = config_data.get("values", {})
            kept_off = str(values.get("EnableMacroInOffMode", "True")).lower() == "false"
            self.expands_both_in_english = not kept_off
            for key, default in DEFAULTS.items():
                value = values.get(key, default)
                if isinstance(default, bool):
                    value = str(value).lower() == "true"
                elif value not in FORMATS[key]:
                    value = default
                self.options[key] = value
        try:
            rows = sub_tables.read(self.dbus, "ngosen-macro", "Macro") or []
            self.read_failed = False
        except sub_tables.ReadFailed:
            rows, self.read_failed = [], True
        self.drops_scopes = not self.read_failed and not self.dbus.macro_symbols_scoped()
        self.entries = merge_keys(
            row(item.get("Key", ""), item.get("Value", ""), item.get("Scope"))
            for item in rows
            if item.get("Key")
        )
        self.saved_state = self.state()

    def reset(self):
        self.options = dict(DEFAULTS)
        self.entries = []

    def is_modified_from_default(self):
        return not is_default(self.options, self.entries)

    def state(self):
        return state(self.options, self.entries)

    def is_modified(self):
        return self.state() != self.saved_state

    def follow(self, value_of):
        """Takes the switches as fcitx5 holds them now; only with nothing waiting to be saved."""
        for key, default in DEFAULTS.items():
            value = value_of(key)
            if isinstance(default, bool) and value is not None:
                self.options[key] = str(value).lower() == "true"
                self.saved_state[key] = self.options[key]

    def save(self):
        """Writes the options and the table. False when fcitx5 cannot be reached or refuses.

        A table that could not be read is left as fcitx5 holds it; a change to it is not saved.
        """
        if self.read_failed and self.entries != self.saved_state["data"]:
            return False
        config_data = self.dbus.get_config()
        if config_data:
            values = config_data.get("values", {})
            for key, value in self.options.items():
                if isinstance(value, bool):
                    # The tray menu may have changed the switch since this page read it.
                    if value == self.saved_state[key]:
                        continue
                    value = "True" if value else "False"
                values[key] = value
            if not self.dbus.set_config(values):
                return False
        elif not self.dbus.iface or any(v != self.saved_state[k] for k, v in self.options.items()):
            return False

        # Another window may have changed the table since this one read it.
        changed = self.entries != self.saved_state["data"]
        if changed and not self.dbus.set_sub_config_list("ngosen-macro", "Macro", self.entries):
            return False
        self.saved_state = self.state()
        return True


def older_engine_text():
    return _("The running Ngó Sen is older than this window. Restart fcitx5, then try again.")


def read_failed_text():
    return _(
        "Could not read the macros, so changes to them cannot be saved. Check that fcitx5 is"
        " running."
    )
