# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What Đoán dấu learned on this machine: how much, showing it, and forgetting it."""

import json
import os
import tempfile
from collections import namedtuple

from i18n import _

from core import my_words
from core.ngosen_call import NO_REPLY, NOT_LOADED, NOT_RUNNING, TOO_OLD, CallError

# Where a run of typing started and ended, as timsen writes them.
START, END = "<s>", "</s>"

# Which chat abbreviations the user keeps as typed, as the engine names the file.
KEPT_SHORTHAND = "kept-chat-shorthand"

Status = namedtuple("Status", "line error table_missing")

# What a file of learned words says it is, so a settings backup is not taken for one.
KIND = "ngosen-learned"
# The first line of a saved dictionary, as timsen writes it.
DICTIONARY_HEADER = "timsen-personal 1"
# The largest count timsen loads.
MAX_COUNT = 2**40


def path(env=os.environ):
    data_home = env.get("XDG_DATA_HOME") or os.path.join(env.get("HOME", ""), ".local", "share")
    return os.path.join(data_home, "ngosen", "learned-diacritics")


def shown_path(file, home=None):
    home = home if home is not None else os.path.expanduser("~")
    return "~" + file[len(home) :] if home and file.startswith(home + os.sep) else file


def how_it_learns(file=None):
    """The lines that say what is learned, what is not, and where it is kept."""
    return [
        _(
            "It learns words Ngó Sen put into a field: words you typed with marks, words you"
            " put back as typed with Backspace as many"
            " times as set, and words typed without marks that Đoán dấu only added marks to and"
            " you left as they were. A guess is left as it was once you type on after it"
            " without putting it back, erasing or changing it; it is usually learned when you"
            " end a later run of typing with a key such as Enter or a full stop. Not words a"
            " guess changed in other ways, such as a fixed typo, and not text from macros."
        ),
        _(
            "While Fix mistyped words is on, a word without marks that Ngó Sen does not know, such"
            " as the name gemini, is learned once you typed it and went on typing twice, so fixing"
            " typos leaves it alone;"
            " after that, each time you type it and go on counts again. Only words of 2 to 10"
            " letters, and not in a terminal or a field that may be a command line. Until a word"
            " is learned, its count stays in memory and starts again when fcitx5 restarts."
        ),
        _(
            "Words the guessing table lacks, such as the name gemini, fade, with marks or without."
            " Once their counts add up to more than 260, they are halved, more than once if"
            " needed, as are the runs of two or three words holding one; a word whose count"
            " reaches zero is forgotten, so Đoán dấu may fix it again. A word you keep typing is"
            " learned again, so it lasts longer than a slip left alone. Words in the table, and"
            " runs of only such words, never fade."
        ),
        _(
            "It keeps runs of one, two and three words with how often each came, and where a"
            " run of typing started and ended. Put together, they can show short sentences you"
            " typed."
        ),
        _(
            "It learns when a run of typing ends: you leave the field, click, press Enter, or"
            " type 200 syllables. Text typed and then deleted with Backspace may still have"
            " been learned."
        ),
        _(
            "Words are kept in lower case with marks placed the new way, so View can look"
            " different from what you typed."
        ),
        _(
            "Never in password or private fields, nor in a terminal when Ngó Sen can tell it"
            " hides what you type, which it judges from signs and can miss. Nothing in Off"
            " mode or with learning off; turning learning off stops it at once."
        ),
        _(
            "Kept in {} as plain text only you can read, saved every 5 minutes when there is"
            " something new and when fcitx5 quits. Nothing is sent anywhere."
        ).format(shown_path(file or path())),
        _(
            "Backspace right after a chat abbreviation gives back what you typed that once; it"
            " still expands the next time. To keep one as typed, turn off Expand for it on the"
            " Quick typing page. Those are kept in {}, and Forget all leaves them."
        ).format(shown_path(os.path.join(os.path.dirname(file or path()), KEPT_SHORTHAND))),
        _(
            "While Đoán dấu or Fix mistyped words is on, a word you erase right after typing it and"
            " type over the same way twice, such as cvais becoming cái, can become that word from then on. Which ones is kept in {}."
        ).format(shown_path((file or path()) + ".corrections")),
        _(
            "A word Đoán dấu changed that you put back as many times as set stays as typed from"
            " then on. Which ones is kept in {}."
        ).format(shown_path((file or path()) + ".kept")),
        _(
            "In BiAn, a word you give back as typed with the Ctrl tap stays as typed the next time, until"
            " a tap changes it to Vietnamese. Which ones is kept in {}."
        ).format(shown_path((file or path()) + ".bian-keys")),
        _(
            "Your words are kept in {}, as plain text only you can read. Forget all leaves them;"
            " remove them one by one."
        ).format(shown_path(os.path.join(os.path.dirname(file or path()), "my-words"))),
        _("The typing log is separate: it is written only when you choose Save typing log."),
    ]


def phrases(text):
    """(count, words) for each phrase in a saved file, most seen first."""
    found = []
    # The first line names the format.
    for line in text.splitlines()[1:]:
        fields = line.split("\t")
        count = fields[1] if len(fields) > 1 else ""
        if len(fields) < 3 or fields[0] not in ("1", "2", "3") or not _is_count(count):
            continue
        words = fields[2:]
        # A start or end alone counts runs, not anything typed.
        if all(word in (START, END) for word in words):
            continue
        found.append((int(fields[1]), words))
    found.sort(key=lambda phrase: (-phrase[0], phrase[1]))
    return found


def shown(found):
    names = {START: _("(start)"), END: _("(end)")}
    return "\n".join(
        f"{count:>6}  {' '.join(names.get(word, word) for word in words)}" for count, words in found
    )


def remove_files(file):
    """Removes the file, its temporary copy and copies set aside as unreadable, as the engine does.
    The words used lately, the corrections, the words kept as typed, the counts toward them, the
    words given back in BiAn and the numbers of the words forgotten, kept beside it, go too; the chat abbreviations the user keeps as typed stay."""
    folder, name = os.path.split(file)
    folder = folder or "."
    recent = file + ".recent"
    corrections = file + ".corrections"
    put_back = file + ".kept"
    counts = file + ".put-back"
    bian_keys = file + ".bian-keys"
    forgotten = file + ".forgotten"
    for each in (
        file,
        os.path.join(folder, f".{name}.tmp"),
        recent,
        recent + ".tmp",
        corrections,
        corrections + ".tmp",
        put_back,
        put_back + ".tmp",
        counts,
        counts + ".tmp",
        bian_keys,
        bian_keys + ".tmp",
        forgotten,
        forgotten + ".tmp",
    ):
        try:
            os.remove(each)
        except FileNotFoundError:
            pass
    broken = f"{name}.broken"
    try:
        names = os.listdir(folder)
    except FileNotFoundError:
        return
    for each in names:
        rest = each[len(broken) :] if each.startswith(broken) else None
        if rest == "" or (rest and rest[0] == "." and rest[1:].isdigit()):
            try:
                os.remove(os.path.join(folder, each))
            except FileNotFoundError:
                pass
    # The removal lasts through a crash only once the folder is on disk.
    descriptor = os.open(folder, os.O_RDONLY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


class Learned:
    """Asks the Ngó Sen that fcitx5 runs, which holds what it learned since its last save."""

    def __init__(self, dbus, file=None):
        self.dbus = dbus
        self.file = file or path()
        self.my_words_file = os.path.join(os.path.dirname(self.file), "my-words")

    def _call(self, method):
        try:
            return self.dbus.call_ngosen(method), None
        except CallError as e:
            return None, e

    def _save(self):
        """A line saying why the file may not hold all that was learned, or None."""
        result, error = self._call("SaveLearned")
        if error is not None:
            # Only with no Ngó Sen running is the file all there is.
            if error.name in NOT_RUNNING or error.name in NOT_LOADED:
                return None
            return _why(
                error,
                _("Ngó Sen did not answer, so this may not show all it learned. Try again."),
                _("Could not save what was learned: {}"),
            )
        if str(result[0]) == "failed":
            return _("Could not save what was learned: {}").format(result[1])
        return None

    def _read(self):
        try:
            with open(self.file, encoding="utf-8", errors="replace") as f:
                return f.read()
        except FileNotFoundError:
            return ""

    def status(self):
        """A Status for the page: the line under the buttons, and whether the table is missing."""
        result, _error = self._call("DiacriticsStatus")
        missing = result is not None and str(result[0]) == "missing"
        if result is not None and str(result[1]):
            line = _("Could not read what was learned: {}. Forget all starts it over.")
            return Status(line.format(result[1]), True, missing)
        failed = self._save()
        if failed:
            return Status(failed, True, missing)
        try:
            count = len(phrases(self._read()))
        except OSError as e:
            return Status(
                _("Could not read what was learned: {}").format(e.strerror), True, missing
            )
        if not count:
            return Status(_("Nothing learned yet."), False, missing)
        return Status(_("Phrases learned: {}.").format(count), False, missing)

    def view(self):
        """(text to show, None), or (None, a line saying why it cannot be shown)."""
        failed = self._save()
        if failed:
            return None, failed
        try:
            found = phrases(self._read())
        except OSError as e:
            return None, _("Could not read what was learned: {}").format(e.strerror)
        return (shown(found) if found else _("Nothing learned yet.")), None

    def bundle(self):
        """(what was learned and the user's own words, for a file, None), or (None, why not)."""
        failed = self._save()
        if failed:
            return None, failed
        try:
            dictionary = self._read()
            mine = my_words.read(self.my_words_file)
        except OSError as e:
            return None, _("Could not read what was learned: {}").format(e.strerror)
        return {"dictionary": dictionary, "my_words": my_words.text(mine) if mine else ""}, None

    def export(self, file):
        """(whether it was written, a line saying so or why not)."""
        data, failed = self.bundle()
        if failed:
            return False, failed
        try:
            write_private(file, {**data, "meta": {"kind": KIND, "version": 1}})
        except OSError as e:
            return False, _("Could not write the file: {}").format(e.strerror)
        return True, _("Saved what Đoán dấu learned to {}.").format(file)

    def take_in(self, data):
        """Adds what a file holds to what was learned, each phrase at the larger of its two
        counts, so taking in a file twice is taking it in once. (whether it was all taken in,
        a line saying so or why not)."""
        mine = my_words.parse(data.get("my_words", ""))
        if mine:
            added, line = my_words.MyWords(self.dbus, self.my_words_file).merge(mine)
            if not added:
                return False, line
        if not phrases(data.get("dictionary", "")):
            if not mine:
                return False, _("Could not add the learned words: {}").format(
                    _("the file holds no learned words")
                )
            return True, _("Added what the file holds.")
        try:
            result, error = self.dbus.call_ngosen("ImportLearned", data["dictionary"])
        except CallError as e:
            return False, _why(
                e,
                _("Ngó Sen did not answer, so it may not have added them. Try again."),
                _("Could not add the learned words: {}"),
                off=_("Start fcitx5, then add the learned words again."),
            )
        if str(result) == "imported":
            return True, _("Added what the file holds.")
        if str(result) == "closed":
            return False, _("Turn on learning, then add them again.")
        return False, _("Could not add the learned words: {}").format(error)

    def forget(self):
        """(whether it was forgotten, a line saying so or why not)."""
        result, error = self._call("ForgetLearned")
        if error is None:
            if result[0]:
                return True, _("Forgot everything Đoán dấu learned.")
            return False, _("Could not forget: {}").format(result[1])
        if error.name in NOT_RUNNING or error.name in NOT_LOADED:
            # Nothing runs that holds what was learned, so the file is all of it.
            try:
                remove_files(self.file)
            except OSError as e:
                return False, _("Could not forget: {}").format(e.strerror)
            return True, _("Forgot everything Đoán dấu learned.")
        return False, _why(
            error,
            _("Ngó Sen did not answer, so it may not have forgotten. Try again."),
            _("Could not forget: {}"),
        )


def _is_count(text):
    return text.isascii() and text.isdigit()


def loads(text):
    """Whether the engine takes in this saved dictionary. It refuses a whole file for one bad
    line, after the rest of a backup is in, so this takes only what timsen writes."""
    head, *lines = text.removesuffix("\n").split("\n")
    return head == DICTIONARY_HEADER and all(_is_line(line) for line in lines)


def _is_line(line):
    size, *rest = line.split("\t")
    if size not in ("1", "2", "3") or len(rest) != int(size) + 1:
        return False
    return _is_count(rest[0]) and int(rest[0]) <= MAX_COUNT


def _is_text(value):
    """Whether D-Bus and a file can both hold it: no NUL, no half of a surrogate pair."""
    try:
        return isinstance(value, str) and b"\0" not in value.encode("utf-8")
    except UnicodeEncodeError:
        return False


def write_private(file, data):
    """Writes data as JSON that only the user can read: it can show what was typed."""
    # A new file, not one already there that others may hold open, renamed over the old one.
    descriptor, unfinished = tempfile.mkstemp(dir=os.path.dirname(os.path.abspath(file)))
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
        os.replace(unfinished, file)
    except BaseException:
        os.unlink(unfinished)
        raise


def checked(data):
    """What a file of learned words holds, as text; raises ValueError when it is damaged."""
    if not isinstance(data, dict):
        raise ValueError(_("the file holds no learned words"))
    found = {name: data.get(name, "") for name in ("dictionary", "my_words")}
    dictionary, mine = found.values()
    if not (
        all(_is_text(value) for value in found.values())
        and (not dictionary or loads(dictionary))
        and (not mine or my_words.is_file(mine))
    ):
        raise ValueError(_("the learned words in the file are damaged"))
    return found


def load(file):
    """Reads a file written by Learned.export; raises OSError or ValueError."""
    with open(file, encoding="utf-8") as f:
        try:
            data = json.load(f)
        except RecursionError:
            raise ValueError("the file is nested too deep") from None
    meta = data.get("meta") if isinstance(data, dict) else None
    if not isinstance(meta, dict) or meta.get("kind") != KIND:
        raise ValueError(_("this is not a file of learned words"))
    return checked(data)


class NewWords:
    """Words Đoán dấu learned that its table lacks or barely holds. The user's own
    words are left out: forgetting one would bring it back from their file."""

    def __init__(self, dbus, my_words_file=None):
        self.dbus = dbus
        self.my_words_file = my_words_file or my_words.path()

    def entries(self):
        """([(word, count)], None), or (None, a line saying why they cannot be shown)."""
        try:
            open_, listing = self.dbus.call_ngosen("LearnedNewWords")
        except CallError as e:
            return None, _why(
                e,
                _("Ngó Sen did not answer. Try again."),
                _("Could not read the new words: {}"),
                off=_("Start fcitx5 to see the new words one by one."),
            )
        if not open_:
            return None, _("Turn on learning to see the new words.")
        try:
            phrases = my_words.read(self.my_words_file)
        except OSError:
            phrases = []
        mine = {word.casefold() for phrase in phrases for word in phrase.split()}
        found = []
        for line in str(listing).splitlines():
            word, _sep, count = line.partition("\t")
            if word and _is_count(count) and word.casefold() not in mine:
                found.append((word, int(count)))
        return found, None

    def forget(self, word):
        """(whether it was forgotten, a line saying so or why not)."""
        try:
            result, error = self.dbus.call_ngosen("ForgetLearnedWord", word)
        except CallError as e:
            return False, _why(
                e,
                _("Ngó Sen did not answer, so it may not have forgotten. Try again."),
                _("Could not forget it: {}"),
            )
        if str(result) == "forgotten":
            return True, _("Forgot {}. It is learned again if you keep typing it.").format(word)
        if str(result) == "closed":
            return False, _("Turn on learning first.")
        return False, _("Could not forget it: {}").format(error)


def _why(error, no_reply, other, off=None):
    """Why a call to a Ngó Sen that may hold more than the file failed."""
    if off and (error.name in NOT_RUNNING or error.name in NOT_LOADED):
        return off
    if error.name == TOO_OLD:
        return _("The running Ngó Sen is older than this window. Restart fcitx5, then try again.")
    if error.name == NO_REPLY:
        return no_reply
    if error.name is None:
        return _("No desktop session bus, so Ngó Sen cannot be reached.")
    return other.format(error.message or error.name)
