# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Words and phrases the user adds for Đoán dấu: they never fade."""

import errno
import os
import tempfile

from i18n import _

from core.ngosen_call import NO_REPLY, NOT_LOADED, NOT_RUNNING, TOO_OLD, CallError

# The first line of the file, as the engine reads it.
HEADER = "ngosen-my-words 1"
# A phrase longer than this is a sentence, which suggestions never offer whole.
MAX_WORDS = 6


def path(env=os.environ):
    data_home = env.get("XDG_DATA_HOME") or os.path.join(env.get("HOME", ""), ".local", "share")
    return os.path.join(data_home, "ngosen", "my-words")


def tidy(phrase):
    """The phrase with single spaces between its words."""
    return " ".join(str(phrase).split())


def joined(found, more):
    """`found` and the phrases of `more` it lacks, case aside."""
    out = list(found)
    for phrase in (tidy(p) for p in more):
        if phrase and phrase.casefold() not in {p.casefold() for p in out}:
            out.append(phrase)
    return out


def is_file(text):
    return text.partition("\n")[0].strip() == HEADER


def parse(text):
    """The phrases of a file's text; none when it is of another kind."""
    text = str(text)
    return joined([], text.partition("\n")[2].splitlines()) if is_file(text) else []


def text(phrases):
    return HEADER + "\n" + "".join(f"{phrase}\n" for phrase in phrases)


def read(file):
    """The phrases of the file. An OSError when it holds something else, as writing what could be
    read of it would lose the rest."""
    try:
        # Some editors put a byte order mark first.
        with open(file, encoding="utf-8-sig") as f:
            saved = f.read()
    except FileNotFoundError:
        return []
    except UnicodeDecodeError as e:
        raise OSError(errno.EINVAL, _("{} is not UTF-8 text").format(file)) from e
    if saved.strip() and not is_file(saved):
        raise OSError(errno.EINVAL, _("the first line of {} must be “{}”").format(file, HEADER))
    return parse(saved)


def write(file, phrases):
    """Replaces the file whole, readable by the user only."""
    folder = os.path.dirname(file)
    os.makedirs(folder, exist_ok=True)
    # mkstemp makes the file private and its name unique to this writer.
    descriptor, unfinished = tempfile.mkstemp(dir=folder, suffix=".tmp")
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8") as f:
            f.write(text(phrases))
        os.replace(unfinished, file)
    except BaseException:
        os.unlink(unfinished)
        raise


class MyWords:
    """The file of the user's own words; the Ngó Sen that fcitx5 runs reads it again on each
    change, and at start when it is not running."""

    def __init__(self, dbus, file=None):
        self.dbus = dbus
        self.file = file or path()

    def phrases(self):
        """(the phrases, None), or (None, a line saying why they cannot be shown)."""
        try:
            return read(self.file), None
        except OSError as e:
            return None, _("Could not read your words: {}").format(e.strerror)

    def add(self, phrase):
        """(whether it was added, a line saying so or why not)."""
        phrase = tidy(phrase)
        if not phrase:
            return False, _("Type a word or phrase first.")
        if len(phrase.split()) > MAX_WORDS:
            return False, _("A phrase can have at most {} words.").format(MAX_WORDS)
        return self._change(lambda found: joined(found, [phrase]), _("Added {}.").format(phrase))

    def remove(self, phrase):
        return self._change(
            lambda found: [p for p in found if p != phrase],
            _("Removed {}. Đoán dấu forgets it in time unless you keep typing it.").format(phrase),
        )

    def merge(self, phrases):
        """Adds the phrases not here yet, as importing a backup does."""
        return self._change(lambda found: joined(found, phrases), _("Your words were added."))

    def _change(self, change, done):
        try:
            write(self.file, change(read(self.file)))
        except OSError as e:
            return False, _("Could not save your words: {}").format(e.strerror)
        why = reload(self.dbus)
        return (False, why) if why else (True, done)


def reload(dbus):
    """None once the running Ngó Sen took the file in, or a line saying why it did not."""
    try:
        result, error = dbus.call_ngosen("ReloadMyWords")
    except CallError as e:
        # Read when Ngó Sen starts or Đoán dấu opens.
        if e.name in NOT_RUNNING or e.name in NOT_LOADED:
            return None
        if e.name == TOO_OLD:
            return _(
                "The running Ngó Sen is older than this window. Restart fcitx5, then try again."
            )
        if e.name == NO_REPLY:
            return _("Ngó Sen did not answer. Try again.")
        if e.name is None:
            return _("No desktop session bus, so Ngó Sen cannot be reached.")
        return _("Could not use your words: {}").format(e.message or e.name)
    if str(result) == "failed":
        return _("Could not use your words: {}").format(error)
    return None
