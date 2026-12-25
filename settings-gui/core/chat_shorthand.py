# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The chat abbreviations Ngó Sen expands, shown in the Macros table after the user's own."""

from collections import namedtuple

from i18n import N_, _

from core.ngosen_call import NO_REPLY, NOT_LOADED, NOT_RUNNING, TOO_OLD, CallError

Entry = namedtuple("Entry", "key text kept")

# What the Macros table can show, in the order the page offers them.
FILTERS = (
    ("all", N_("All")),
    ("mine", N_("Yours")),
    ("builtin", N_("Built-in")),
    ("off", N_("Turned off")),
)


def parse(listing):
    """The entries of a listing as the engine gives it, by key."""
    found = []
    for line in str(listing).splitlines():
        fields = line.split("\t")
        if len(fields) >= 2 and fields[0]:
            found.append(Entry(fields[0], fields[1], len(fields) > 2 and fields[2] == "kept"))
    found.sort(key=lambda entry: entry.key)
    return found


def own_keys(macros):
    # The engine ignores case in macro keys, and a macro of the user's wins over a built-in one.
    # Built-in ones expand only while typing Vietnamese, where a macro set to English is not used.
    return {entry["Key"].lower() for entry in macros if entry.get("Scope") != "English"}


def shows(kind, builtin, kept, needle, key, text):
    """Whether a row of the Macros table passes the filter and the search text."""
    if kind == "mine" and builtin or kind == "builtin" and not builtin:
        return False
    if kind == "off" and not (builtin and kept):
        return False
    needle = needle.casefold()
    return not needle or needle in key.casefold() or needle in text.casefold()


def source(builtin, shadowed=False, kept=False):
    """What a row says about where it comes from."""
    if not builtin:
        return _("Yours")
    if shadowed:
        return _("Built-in · your macro is used")
    if kept:
        return _("Built-in · kept as typed")
    return _("Built-in")


def count_line(own, entries):
    """How many macros of the user's and built-in abbreviations there are, and how many are off."""
    if entries is None:
        return _("{} yours").format(own)
    off = sum(entry.kept for entry in entries)
    if off:
        return _("{} yours · {} built-in, {} turned off").format(own, len(entries), off)
    return _("{} yours · {} built-in").format(own, len(entries))


BUILTIN_HINT = N_(
    "A built-in abbreviation cannot be removed: turn off Expand to keep it as typed, or change the"
    " full text and press Add to make a macro of your own."
)


# Offered while chat abbreviations are off, in place of their switch.
OFFER = N_("Built-in chat abbreviations…")
OFFER_HINT = N_("Adds words such as ko → không and dc → được to the macro table.")
PREVIEW_TITLE = N_("{} abbreviations often typed in chat")
PREVIEW_TEXT = N_(
    "Type the short form and a space to get the full word. Untick the ones you do not want."
    " Once on, they show in the macro table, where each can be turned off. They do not expand"
    " in the address bar, in password fields or on the command line."
)
# For someone who turned them on in terminals before.
PREVIEW_TEXT_TERMINALS = N_(
    "Type the short form and a space to get the full word. Untick the ones you do not want."
    " Once on, they show in the macro table, where each can be turned off. They do not expand"
    " in the address bar or in password fields; in terminals they can, as you chose before."
)
PREVIEW_NOTE = N_("Where one matches a macro of yours, yours is used.")


def turn_on_label(ticked):
    return _("Turn on {}").format(ticked) if ticked is not None else _("Turn on")


def preview_text(in_terminals):
    return _(PREVIEW_TEXT_TERMINALS if in_terminals else PREVIEW_TEXT)


def kept_after(entries, seen, ticked):
    """The keys to keep as typed: those Ngó Sen keeps now, changed only where the user changed a
    box since the preview showed them, so a change made in the list meanwhile stays."""
    kept = {entry.key for entry in entries if entry.kept}
    for key, was in seen.items():
        if ticked.get(key, was) != was:
            (kept.discard if ticked[key] else kept.add)(key)
    return sorted(kept)


def preview_title(entries):
    return _(PREVIEW_TITLE).format(len(entries)) if entries else _(OFFER).rstrip("…")


class ChatShorthand:
    """Asks the Ngó Sen that fcitx5 runs, which holds the list and the ones kept as typed."""

    def __init__(self, dbus):
        self.dbus = dbus

    def entries(self):
        """(the entries, None), or (None, a line saying why they cannot be shown)."""
        try:
            return parse(self.dbus.call_ngosen("ChatShorthandList")), None
        except CallError as e:
            return None, _why(e, _("Could not read the abbreviations: {}"))

    def kept(self):
        """The keys kept as typed, or None when the running Ngó Sen has no list to give; raises
        CallError when it did not answer."""
        try:
            entries = parse(self.dbus.call_ngosen("ChatShorthandList"))
        except CallError as e:
            if e.name in (*NOT_RUNNING, *NOT_LOADED, TOO_OLD, None):
                return None
            raise
        # An empty listing means the table could not be read, not that none is turned off.
        return [entry.key for entry in entries if entry.kept] if entries else None

    def keep_only(self, keys):
        """Keeps exactly these keys as typed; False when one could not be changed. A key this
        Ngó Sen has no abbreviation for is passed over."""
        entries, _why_not = self.entries()
        if not entries:
            return False
        wanted = {key.lower() for key in keys}
        # Keeping first: a Ngó Sen that cannot keep one must not lose the keys kept so far. One
        # listed as kept is kept again, since a save that failed leaves it in memory only.
        keep = [(entry.key, False) for entry in entries if entry.key in wanted]
        expand = [(entry.key, True) for entry in entries if entry.kept and entry.key not in wanted]
        # With none to keep, keeping one it already keeps shows that Undo can put them back.
        keep = keep or [(key, False) for key, _expands in expand[:1]]
        return all(self.set_expands(key, expands)[0] for key, expands in keep + expand)

    def set_expands(self, key, expands):
        """(whether it was saved, a line saying so or why not)."""
        method = "ExpandShorthandAgain" if expands else "KeepShorthandAsTyped"
        failed = _("Could not change “{}”: {}")
        try:
            done, error = self.dbus.call_ngosen(method, key)
        except CallError as e:
            return False, _why(e, failed.format(key, "{}"))
        if not done:
            return False, failed.format(key, error)
        if expands:
            return True, _("Saved “{}”: expands.").format(key)
        return True, _("Saved “{}”: kept as typed.").format(key)


def _why(error, other):
    if error.name in NOT_RUNNING or error.name in NOT_LOADED:
        return _("Ngó Sen is not running. Type something with it, then try again.")
    if error.name == TOO_OLD:
        return _("The running Ngó Sen is older than this window. Restart fcitx5, then try again.")
    if error.name == NO_REPLY:
        return _("Ngó Sen did not answer. Try again.")
    if error.name is None:
        return _("No desktop session bus, so Ngó Sen cannot be reached.")
    return other.format(error.message or error.name)
