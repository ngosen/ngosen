# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Macro lists in the text file Unikey, EVKey and ibus-bamboo read: one `key:text` per line.

A text of several lines stays on its line, with EVKey's mark for each line break.
"""

import os
from typing import NamedTuple

from i18n import N_, _

from core import macros

# Unikey reads the version from this line; 1 means UTF-8 text.
HEADER = ";DO NOT DELETE THIS LINE*** version=1 ***"
# EVKey reads Unikey's files but writes its own: this starts the first line, `key||text` the rest.
EVKEY_HEADER = "\x04<<"
# ibus-bamboo starts its file with this; there a line after # or ; is a comment.
IBUS_BAMBOO_HEADER = "# DO NOT DELETE THIS LINE"
# EVKey keeps a macro's text on one line by writing this for each line break in it.
EVKEY_LINE_BREAK = "\ufffe"
FILE_NAME = "ngosen-macros.txt"
# Ngó Sen for Windows saves this kind when a macro is too long for Unikey or holds an emoji.
TABS_SUFFIX = ".tsv"
FILTER = N_("Macro Lists (*.txt);;All Files (*)")
FILTER_NAME = N_("Macro Lists (*.txt)")
OPEN_FILTER = N_("Macro Lists (*.txt *.tsv);;All Files (*)")
OPEN_FILTER_NAME = N_("Macro Lists (*.txt, *.tsv)")
HINT = N_("Bring your macros from Unikey, EVKey or ibus-bamboo, or take them to another computer.")
EMPTY_HINT = N_("Coming from Unikey or EVKey? Add ukmacro.txt or evkmacro.txt from a file.")
# A line that limits the keys after its scope word to one kind of typing. It holds no colon, so
# Unikey skips it, as it skips every line without one.
SCOPE_LINE = ";ngosen"
SCOPE_WORDS = {"vietnamese": "Vietnamese", "english": "English"}
# A message names this many keys or line numbers, then says how many more there are.
MOST_NAMED = 5


class Read(NamedTuple):
    entries: list  # {"Key", "Value"} dicts, one per key
    skipped: list  # line numbers that hold no usable macro


class Merged(NamedTuple):
    entries: list
    added: int
    differing: list  # {"Key", "Value"} from the file, for keys the user already had


def _decode(data, name):
    # Unikey on Windows can save UTF-16; only a byte order mark tells it apart.
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16")
    try:
        return data.decode("utf-8-sig")
    except UnicodeDecodeError:
        raise ValueError(
            _(
                "Could not add from “{}”: it is not Unicode text. If it came from Unikey, open"
                " its macro table there and save it again, then add that file."
            ).format(name)
        ) from None


def _entry(key, value):
    """The macro of a line, or None when it holds none."""
    key, value = key.strip(), value.replace(EVKEY_LINE_BREAK, "\n")
    # fcitx5 cannot take a NUL over D-Bus, and one bad row would block the whole table.
    control = any(ord(c) < 32 and c not in "\t\n" for c in value)
    if not key or not value.strip("\n") or control or macros.is_invalid_key(key):
        return None
    return {"Key": key, "Value": value}


def parse_tabs(text):
    """The macros of a file with a tab after each key. It has no header and no comments, and the
    texts are as the user wrote them."""
    entries, skipped = [], []
    for number, line in enumerate(text.split("\n"), 1):
        line = line.removesuffix("\r")
        key, _tab, value = line.partition("\t")
        entry = _entry(key, value)
        if entry:
            entries.append(entry)
        elif line.strip():
            skipped.append(number)
    return Read([macros.row(e["Key"], e["Value"]) for e in macros.merge_keys(entries)], skipped)


def parse(text):
    entries, skipped, scopes = [], [], {}
    evkey = text.startswith(EVKEY_HEADER)
    separator = "||" if evkey else ":"
    has_comments = text.startswith(IBUS_BAMBOO_HEADER)
    # splitlines() would also break at U+2028 and other separators a macro's text may hold.
    for number, line in enumerate(text.split("\n"), 1):
        line = line.strip()
        header = number == 1 and (evkey or "DO NOT DELETE THIS LINE" in line)
        if not header and not evkey and ":" not in line and line.split(" ")[0] == SCOPE_LINE:
            word, *keys = line.split()[1:] or [""]
            if word in SCOPE_WORDS:
                scopes.update({key.lower(): SCOPE_WORDS[word] for key in keys})
            continue
        if not line or header:
            continue
        key, found, value = line.partition(separator)
        # Unikey and EVKey have no comments, so a key may begin with either mark; a line that holds
        # no key after one is a note.
        is_note = has_comments or not found or any(c.isspace() for c in key.strip())
        if line.startswith(("#", ";")) and is_note:
            continue
        entry = _entry(key, value.strip())
        if entry:
            entries.append(entry)
        else:
            skipped.append(number)
    merged = macros.merge_keys(entries)
    return Read(
        [macros.row(e["Key"], e["Value"], scopes.get(e["Key"].lower())) for e in merged], skipped
    )


def read(path):
    """The macros in a file; raises OSError, or ValueError with a line for the user."""
    with open(path, "rb") as f:
        data = f.read()
    name = os.path.basename(path)
    text = _decode(data, name)
    # Saving here writes Unikey's kind whatever the file is called.
    tabs = name.lower().endswith(TABS_SUFFIX) and not text.startswith((HEADER, EVKEY_HEADER))
    found = parse_tabs(text) if tabs else parse(text)
    if not found.entries:
        text = _(
            "No macros found in “{}”. Each line needs the form abbreviation:full text,"
            " for example hn:Hà Nội."
        ).format(name)
        raise ValueError(" ".join(filter(None, [text, _skipped_text(found.skipped)])))
    return found


def merge(own, found):
    """Adds the file's macros to the user's; a key the user already has keeps the user's text."""
    have = {entry["Key"].lower(): entry["Value"] for entry in own}
    entries = [dict(entry) for entry in own]
    added, differing = 0, []
    for entry in found:
        mine = have.get(entry["Key"].lower())
        if mine is None:
            entries.append(dict(entry))
            added += 1
        elif mine != entry["Value"]:
            differing.append(dict(entry))
    return Merged(entries, added, differing)


def take_from_file(entries, differing):
    """The user's macros with the file's text for the keys that differed."""
    theirs = {entry["Key"].lower(): entry["Value"] for entry in differing}
    return [{**e, "Value": theirs.get(e["Key"].lower(), e["Value"])} for e in entries]


def _scope_lines(entries):
    words = {scope: word for word, scope in SCOPE_WORDS.items()}
    for scope, word in words.items():
        keys = [entry["Key"] for entry in entries if macros.scope_of(entry) == scope]
        # A colon would make the line a macro to Unikey, and a space would split the key in two.
        keys = [key for key in keys if ":" not in key and not any(c.isspace() for c in key)]
        if keys:
            yield " ".join([SCOPE_LINE, word, *keys])


def write(path, entries):
    lines = [HEADER, *_scope_lines(entries)]
    for entry in entries:
        text = EVKEY_LINE_BREAK.join(entry["Value"].replace("\r\n", "\n").split("\n"))
        lines.append(f"{entry['Key']}:{text}")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


def _some(items):
    shown = ", ".join(str(item) for item in items[:MOST_NAMED])
    if len(items) > MOST_NAMED:
        shown += " " + _("and {} more").format(len(items) - MOST_NAMED)
    return shown


def added_text(name, merged):
    return _("Added {} macros from “{}”.").format(merged.added, name)


def _skipped_text(skipped):
    if not skipped:
        return ""
    return _("Skipped lines that hold no macro: {}.").format(_some(skipped))


def details_text(merged, skipped):
    """What the user may want to check after adding a file: kept texts and unusable lines."""
    parts = []
    if merged.differing:
        keys = [entry["Key"] for entry in merged.differing]
        parts.append(_("Kept your text where the file differs: {}.").format(_some(keys)))
    if skipped:
        parts.append(_skipped_text(skipped))
    return " ".join(parts)


def took_text(keys):
    return _("Now using the file's text for: {}.").format(_some(keys))


def nothing_new_text(path):
    return _("Nothing to add from “{}”: you already have every macro in it.").format(
        os.path.basename(path)
    )


def saved_text(name, count):
    return _("Saved {} macros to “{}”.").format(count, name)


def error_text(path, error):
    if isinstance(error, ValueError):
        return str(error)
    return _("Could not open “{}”: {}").format(os.path.basename(path), error.strerror or error)
