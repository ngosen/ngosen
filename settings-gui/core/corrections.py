# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The words Đoán dấu changes because the user typed them over, and stopping one."""

import os
import tempfile
from collections import namedtuple

from i18n import _

from core import learned
from core.ngosen_call import NO_REPLY, NOT_LOADED, NOT_RUNNING, TOO_OLD, CallError

Correction = namedtuple("Correction", "typed meant")

# The first line of the file, as the engine writes it.
HEADER = "ngosen-corrections 1"


def path(env=os.environ):
    return learned.path(env) + ".corrections"


def parse(listing):
    """The corrections in lines of the word typed, a tab and the word it becomes, by word typed."""
    found = []
    for line in str(listing).splitlines():
        fields = line.split("\t")
        if len(fields) == 2 and all(fields):
            found.append(Correction(*fields))
    found.sort()
    return found


def _read(file):
    """The corrections kept in `file`, or None when it is of another kind."""
    try:
        with open(file, encoding="utf-8", errors="replace") as f:
            text = f.read()
    except FileNotFoundError:
        return []
    first, _sep, rest = text.partition("\n")
    return parse(rest) if first == HEADER else None


def read_file(file):
    """The corrections kept in `file`; none when it is missing or of another kind."""
    return _read(file) or []


def drop_from_file(file, typed):
    """Writes `file` again without the correction of `typed`, as the engine would."""
    kept = _read(file)
    if kept is None:
        raise OSError(0, _("the file is not one Ngó Sen wrote"))
    left = [entry for entry in kept if entry.typed != typed]
    if not left:
        try:
            os.remove(file)
        except FileNotFoundError:
            pass
        return
    # mkstemp makes the file private and its name unique to this writer.
    descriptor, unfinished = tempfile.mkstemp(dir=os.path.dirname(file), suffix=".tmp")
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8") as f:
            f.write(HEADER + "\n" + "".join(f"{e.typed}\t{e.meant}\n" for e in left))
        os.replace(unfinished, file)
    except BaseException:
        os.unlink(unfinished)
        raise


def line(entries):
    """What goes beside the list: how many words it changes, or that there are none."""
    if not entries:
        return _("It changes no word you typed over yet.")
    return _("Words it changes: {}.").format(len(entries))


class Corrections:
    """Asks the Ngó Sen that fcitx5 runs, which holds the corrections learned since its last
    save; the file holds them all when Đoán dấu is not open."""

    def __init__(self, dbus, file=None):
        self.dbus = dbus
        self.file = file or path()

    def _from_file(self, what):
        try:
            return what(), None
        except OSError as e:
            return None, _("Could not read the words it changes: {}").format(e.strerror)

    def entries(self):
        """(the corrections, None), or (None, a line saying why they cannot be shown)."""
        try:
            open_, listing = self.dbus.call_ngosen("LearnedCorrections")
        except CallError as e:
            if e.name in NOT_RUNNING or e.name in NOT_LOADED:
                return self._from_file(lambda: read_file(self.file))
            return None, _why(e, _("Could not read the words it changes: {}"))
        if not open_:
            return self._from_file(lambda: read_file(self.file))
        return parse(listing), None

    def drop(self, typed):
        """(whether it no longer changes `typed`, a line saying so or why not)."""
        done = _("{} stays as typed from now on.").format(typed)
        try:
            result, error = self.dbus.call_ngosen("DropCorrection", typed)
        except CallError as e:
            if not (e.name in NOT_RUNNING or e.name in NOT_LOADED):
                return False, _why(e, _("Could not stop changing it: {}"))
            result, error = "closed", ""
        if str(result) == "dropped":
            return True, done
        if str(result) == "failed":
            return False, _("Could not stop changing it: {}").format(error)
        try:
            drop_from_file(self.file, typed)
        except OSError as e:
            return False, _("Could not stop changing it: {}").format(e.strerror)
        # Đoán dấu turned on since the first answer read the file before it changed.
        try:
            result, error = self.dbus.call_ngosen("DropCorrection", typed)
        except CallError:
            return True, done
        if str(result) == "failed":
            return False, _("Could not stop changing it: {}").format(error)
        return True, done


def _why(error, other):
    if error.name == TOO_OLD:
        return _("The running Ngó Sen is older than this window. Restart fcitx5, then try again.")
    if error.name == NO_REPLY:
        return _("Ngó Sen did not answer. Try again.")
    if error.name is None:
        return _("No desktop session bus, so Ngó Sen cannot be reached.")
    return other.format(error.message or error.name)
