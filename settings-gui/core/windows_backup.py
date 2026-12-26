# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Backups made by Ngó Sen for Windows, turned into the shape of a Linux one."""

import re

from i18n import _

from core import learned, macros, my_words

EDITION = "windows"
# The newest format this version reads.
VERSION = 1

BOTH = {"1": "True", "0": "False"}
SWITCHES = (
    "ModernStyle",
    "ShortFinals",
    "ShortOnsets",
    "RawWordAfterSlash",
    "AutoNonVnRestore",
    "PreferEnglish",
    "EnableDictionary",
    "DoubleSpaceToPeriod",
    "DoubleHyphenToEmDash",
    "AutoCapitalizeAfterPunctuation",
    "ChatShorthand",
    "GuessDiacritics",
    "FixTypos",
    "FixMisspellings",
    "LearnDiacritics",
    "ConvertStripDiacritics",
)
CHARSETS = (
    "Unicode",
    "BKHCM 1",
    "BKHCM 2",
    "NCR Decimal",
    "NCR Hex",
    "TCVN3 (ABC)",
    "UTF-8",
    "Unicode C string Decimal",
    "Unicode C string Hex",
    "Unicode tổ hợp",
    "VIQR",
    "VISCII",
    "VNI Windows",
    "VPS",
    "Vietware Full",
    "Vietware X",
    "Windows 1258 codepage",
)
METHODS = ("Telex", "VNI", "Telex + VNI", "Telex + VNI + VIQR", "VIQR", "Microsoft layout")
PLACES = {"disabled": "Disabled", "non-start": "Non-Start", "everywhere": "Everywhere"}


def _same(values):
    return {value.lower(): value for value in values}


# What each Windows setting is called here, and its values by their lower case name there.
SETTINGS = {
    **{name: (name, BOTH) for name in SWITCHES},
    "Macros": ("EnableMacro", BOTH),
    "CapitalizeMacros": ("CapitalizeMacro", BOTH),
    "CapitalizeLineStart": ("CapitalizeStartOfText", BOTH),
    "InputMethod": ("InputMethod", _same(METHODS)),
    "OutputCharset": ("OutputCharset", _same(CHARSETS)),
    "ConvertFrom": ("ConvertFrom", _same(CHARSETS)),
    "ConvertTo": ("ConvertTo", _same(CHARSETS)),
    "W2U": ("W2U", PLACES),
    "BracketTransform": ("BracketTransform", PLACES),
    "LockWordKey": ("LockWordModifier", {"ctrl": "Ctrl", "shift": "Shift", "off": "Disabled"}),
    "TrayIcon": ("TrayIconKind", {"colour": "Colour icon", "letters": "V / E"}),
    "ConvertCase": (
        "ConvertCase",
        {
            "0": "Keep",
            "1": "UPPER CASE",
            "2": "lower case",
            "3": "Sentence case",
            "4": "Title Case",
        },
    ),
    "ConvertHotkey": (
        "ConvertKey",
        {
            "off": {},
            "ctrl+shift+f9": {"0": "Control+Shift+F9"},
            "ctrl+alt+f9": {"0": "Control+Alt+F9"},
        },
    ),
}
# Nothing here does what these do, so leaving them out needs no mention.
WINDOWS_ONLY = ("UpdateCheck", "KeepAfter", "Log")


def is_one(data):
    """Whether a parsed backup file came from Windows. The Linux editions never write this key."""
    return isinstance(data, dict) and "windows" in data


def translate(data):
    """The backup as the Linux editions write theirs; raises ValueError when it is damaged.

    meta["skipped"] counts what was in use on Windows and has no place here.
    """
    meta, part = data.get("meta"), data["windows"]
    if not isinstance(part, dict) or not isinstance(meta, dict) or meta.get("edition") != EDITION:
        raise _damaged()
    version = meta.get("version")
    if type(version) is not int or version < 1:
        raise _damaged()
    if version > VERSION:
        raise ValueError(
            _("a newer Ngó Sen for Windows made this file; update Ngó Sen, then restore it again")
        )
    found, skipped = {}, 0
    if "settings" in part:
        found["config"], skipped = _settings(part["settings"], meta.get("program"))
    rows, lost = _macros(_texts(part, "macros", ("key", "text")))
    skipped += lost
    words, lost = _words(_texts(part, "words"))
    skipped += lost
    # The key was not in the first files, which then say nothing about it.
    if "keptAbbreviations" in part:
        found["kept_shorthand"] = _texts(part, "keptAbbreviations")
    # An empty list here leaves the user's own alone: they never used it on Windows.
    if rows:
        found["macros"] = rows
    if words:
        found["dictionary_added"] = words
    # The words go to "Your words" too, or fixing typos would still change them here.
    phrases = part.get("learned", "")
    if not isinstance(phrases, str) or _has_control(phrases, "\t\n"):
        raise _damaged()
    if phrases and not learned.loads(phrases):
        raise _damaged()
    if words or learned.phrases(phrases):
        found["learned"] = {
            "dictionary": phrases,
            "my_words": my_words.text(words) if words else "",
        }
    if not found:
        raise ValueError(_("the file holds nothing to restore here"))
    found["meta"] = {"version": 1, "edition": EDITION, "skipped": skipped}
    return found


def _has_control(text, allowed=""):
    # D-Bus refuses a NUL, and by then other parts of the backup are in.
    return any(ord(c) < 32 and c not in allowed for c in text)


def _damaged():
    return ValueError(_("the backup from Windows is damaged"))


def _on_unless_turned_off(program):
    """Whether the Windows version that made the file had ChatShorthand and FixTypos on by default,
    as those before 1.4 did."""
    found = re.match(r"(\d+)\.(\d+)", str(program))
    return not found or (int(found[1]), int(found[2])) < (1, 4)


def _settings(settings, program):
    """(the settings by their names here, how many had a value this edition does not know)"""
    if not isinstance(settings, dict):
        raise _damaged()
    config, skipped = {}, 0
    for name, value in settings.items():
        # Never changed on Windows, so this machine's stays.
        if value is None or name in WINDOWS_ONLY:
            continue
        ours, values = SETTINGS.get(name, (None, {}))
        if isinstance(value, bool):
            value = int(value)
        known = values.get(str(value).lower())
        if known is None:
            skipped += 1
        else:
            config[ours] = known
    # Off there unless turned on, but on for many here.
    capitals = "AutoCapitalizeAfterPunctuation"
    line_start = "CapitalizeLineStart"
    if capitals in settings and settings[capitals] is None:
        config[capitals] = "False"
    if line_start not in settings:
        # Up to 1.7 one switch there covered the start of a line too.
        if capitals in config:
            config["CapitalizeStartOfText"] = config[capitals]
    elif settings[line_start] is None:
        config["CapitalizeStartOfText"] = "False"
    # Never changed there, so as that version had them; here they may be on.
    for name in ("ChatShorthand", "FixTypos"):
        if name in settings and settings[name] is None:
            config[name] = str(_on_unless_turned_off(program))
    return config, skipped


def _texts(part, name, fields=None):
    """The list called name: of texts, or of dicts holding a text for each of the fields."""
    items = part.get(name, [])
    if not isinstance(items, list):
        raise _damaged()
    for item in items:
        if fields and not isinstance(item, dict):
            raise _damaged()
        if not all(isinstance(text, str) for text in _parts(item, fields)):
            raise _damaged()
    return items


def _parts(item, fields):
    return [item.get(field) for field in fields] if fields else [item]


def _macros(items):
    rows = [{"Key": item["key"], "Value": item["text"]} for item in items]
    usable = [
        row
        for row in rows
        if row["Key"]
        and row["Value"]
        and not macros.is_invalid_key(row["Key"])
        and not _has_control(row["Value"], "\t\n")
    ]
    return macros.merge_keys(usable), len(rows) - len(usable)


def _words(items):
    words = [word.strip() for word in items]
    usable = [word for word in words if len(word.split()) == 1 and not _has_control(word)]
    return list(dict.fromkeys(usable)), len(words) - len(usable)
