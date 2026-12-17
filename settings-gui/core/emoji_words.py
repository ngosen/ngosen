# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Emoji page's lists: which words offer which emoji, and the apps that offer none.

fcitx5 keeps only the user's changes to the default words, so words added to a later version
still reach the user.
"""

import json
import unicodedata

from i18n import _

from core import sub_tables
from core.emoji_table import EMOJI, GROUPS
from core.hotkeys import pretty_format_hotkey_parts

WORDS = ("emoji_words", "Words")
ON_APPS = ("emoji_apps", "Apps")
_BY_EMOJI = {row[0]: row for row in EMOJI}
# A shared file is not a backup: importing it adds words, restoring a backup replaces them.
SHARE_KIND = "ngosen-emoji-words"
MOST_SHARED = 5000
LONGEST_WORD = 40


def clean(word):
    """A word as the engine compares it: lower case, composed, single spaces."""
    return " ".join(unicodedata.normalize("NFC", word).lower().split())


def export_words(words, path):
    """Writes the words the user turned on to path, for others to import. Returns how many."""
    items = [{"Keyword": w, "Emoji": e} for (e, w), on in sorted(words.edits.items()) if on]
    with open(path, "w", encoding="utf-8") as f:
        json.dump(
            {"meta": {"kind": SHARE_KIND, "version": 1}, "emoji_words": items},
            f,
            indent=2,
            ensure_ascii=False,
        )
    return len(items)


def read_shared(path):
    """The (emoji, word) pairs in a shared file; raises OSError or ValueError when it is not one."""
    with open(path, encoding="utf-8") as f:
        try:
            data = json.load(f)
        except RecursionError:
            raise ValueError(_("The emoji words in the file are damaged.")) from None
    meta = data.get("meta") if isinstance(data, dict) else None
    if not isinstance(meta, dict) or meta.get("kind") != SHARE_KIND:
        raise ValueError(_("This is not a file of emoji words exported from Ngó Sen."))
    items = data.get("emoji_words")
    if not isinstance(items, list) or len(items) > MOST_SHARED:
        raise ValueError(_("The emoji words in the file are damaged."))
    pairs = []
    for item in items:
        if not isinstance(item, dict):
            raise ValueError(_("The emoji words in the file are damaged."))
        emoji, word = item.get("Emoji"), clean(str(item.get("Keyword", "")))
        # An emoji this version does not list, a long text, or one D-Bus or the settings file
        # cannot carry is skipped rather than refused.
        if isinstance(emoji, str) and emoji in _BY_EMOJI and _fits(word):
            pairs.append((emoji, word))
    return pairs


def _fits(word):
    try:
        word.encode("utf-8")
    except UnicodeEncodeError:
        return False
    return 0 < len(word) <= LONGEST_WORD and "\0" not in word


def read_failed_text():
    return _(
        "Could not read your changes to the emoji words, so new ones cannot be saved. Check that"
        " fcitx5 is running."
    )


def toggle_hint(menu_keys, emoji_key):
    """How to turn emoji on for one app, with the keys the user set (ModeMenuKey, ShortcutEmoji)."""
    keys = list(menu_keys.values()) if isinstance(menu_keys, dict) else list(menu_keys or [])
    menu = "+".join(pretty_format_hotkey_parts(keys[0])) if keys else ""
    if not menu or not emoji_key:
        return _(
            "Set a mode menu key and an emoji key on the Modes page to turn suggestions on"
            " for one app."
        )
    return _(
        "Suggestions are off until you turn them on. In the app you are typing in, press {menu}"
        " then {key} to turn them on or off for that app. The app keeps its typing mode."
    ).format(menu=menu, key=emoji_key)


class EmojiWords:
    def __init__(self, dbus):
        self.dbus = dbus
        # Follows EnglishEmojiKeywords: off hides the English words, as the engine skips them.
        self.english = True
        # Follows EmojiBuiltinWords: off, only the words the user turned on offer emoji.
        self.builtin = True
        self.load()

    def load(self):
        self.edits = {}
        try:
            rows = sub_tables.read(self.dbus, *WORDS) or []
            self.read_failed = False
        except sub_tables.ReadFailed:
            # Writing back words that were not read would undo the user's changes.
            rows, self.read_failed = [], True
        for item in rows:
            # Kept as written: the engine compares keywords literally, so cleaning could merge two.
            key = (item.get("Emoji", ""), item.get("Keyword", "").strip())
            if all(key):
                self.edits[key] = str(item.get("On", "True")).lower() == "true"
        self._saved = dict(self.edits)
        self.on_apps = self._read_apps()

    # The words of an emoji, as (word, on): its defaults, the user's own, English, then its name's.
    def chips(self, emoji):
        row = _BY_EMOJI.get(emoji, (emoji, 0, "", (), (), ()))
        defaults, others, english = row[3], row[4], self._english(emoji)
        known = (*defaults, *english, *others)
        added = [w for (e, w) in self.edits if e == emoji and w not in known]
        return [(w, self.is_on(emoji, w)) for w in (*defaults, *added, *english, *others)]

    def _english(self, emoji):
        return _BY_EMOJI[emoji][5] if self.english and emoji in _BY_EMOJI else ()

    def is_on(self, emoji, word):
        return self.edits.get((emoji, word), word in self._defaults(emoji))

    def _defaults(self, emoji):
        if not self.builtin or emoji not in _BY_EMOJI:
            return ()
        return (*_BY_EMOJI[emoji][3], *self._english(emoji))

    def toggle(self, emoji, word):
        self._set(emoji, word, not self.is_on(emoji, word))

    def set_all(self, emoji, on):
        """Turns every word of the emoji off, or on: those it comes with and the user's own."""
        row = _BY_EMOJI.get(emoji, (emoji, 0, "", (), (), ()))
        chips = self.chips(emoji)
        # Most emoji have only the words of their name; then all of those are what the user asked for.
        usual = (*row[3], *self._english(emoji)) if row[3] else [w for w, _on in chips]
        for word, was_on in chips:
            own = (emoji, word) in self.edits and word not in (*row[3], *row[4], *row[5])
            self._set(emoji, word, on and (was_on or own or word in usual))

    def any_on(self, emoji):
        return any(on for _w, on in self.chips(emoji))

    def _set(self, emoji, word, on):
        row = _BY_EMOJI.get(emoji)
        known = row is not None and word in (*row[3], *row[4], *row[5])
        # An entry already saying so stays: with the built-in words off, a word turned off would
        # otherwise come back on with them.
        if self.edits.get((emoji, word)) == on:
            return
        # A word of the user's own keeps its entry, so it stays on the page when turned off.
        if known and on == (word in self._defaults(emoji)):
            self.edits.pop((emoji, word), None)
        else:
            self.edits[(emoji, word)] = on

    def add(self, emoji, word):
        """Turns a word on for the emoji; False when it is empty or already there."""
        word = clean(word)
        if not word or any(w == word for w, _on in self.chips(emoji)):
            return False
        self.edits[(emoji, word)] = True
        return True

    def merge(self, pairs):
        """Turns on the words in pairs, except ones the user turned off. Returns how many."""
        added = 0
        for emoji, word in pairs:
            if (emoji, word) in self.edits or self.is_on(emoji, word):
                continue
            self.edits[(emoji, word)] = True
            added += 1
        return added

    def changed(self, emoji):
        return any(e == emoji for e, _w in self.edits)

    def reset(self, emoji):
        self.edits = {key: on for key, on in self.edits.items() if key[0] != emoji}

    def rows(self, query="", group=None, only_on=False):
        """The table's rows that match, as in EMOJI."""
        needle = clean(query)
        shown = []
        for row in EMOJI:
            if group and GROUPS[row[1]] != group:
                continue
            chips = self.chips(row[0])
            if only_on and not any(on for _w, on in chips):
                continue
            if needle and needle != row[0] and not any(needle in w for w, _on in chips):
                continue
            shown.append(row)
        return shown

    def reload_apps(self):
        """Reads the apps again, keeping keyword changes not saved yet."""
        self.on_apps = self._read_apps()

    def _read_apps(self):
        try:
            return sub_tables.apps_in(sub_tables.read(self.dbus, *ON_APPS) or [])
        except sub_tables.ReadFailed:
            # A failed read is not "on in no app".
            return getattr(self, "on_apps", [])

    def _write_apps(self, apps):
        if not self.dbus.set_sub_config_list(*ON_APPS, [{"App": app} for app in apps]):
            return False
        self.on_apps = apps
        return True

    def save_apps(self):
        return self._write_apps(list(self.on_apps))

    def is_modified(self):
        return self.edits != self._saved

    def is_modified_from_default(self):
        return bool(self.edits or self.on_apps)

    def restore_defaults(self):
        self.edits = {}
        self.on_apps = []

    def save(self):
        """Writes the words; words that could not be read are left as fcitx5 holds them."""
        if self.read_failed:
            return not self.is_modified()
        items = [
            {"Keyword": word, "Emoji": emoji, "On": "True" if on else "False"}
            for (emoji, word), on in self.edits.items()
        ]
        if not self.dbus.set_sub_config_list(*WORDS, items):
            return False
        self._saved = dict(self.edits)
        return True
