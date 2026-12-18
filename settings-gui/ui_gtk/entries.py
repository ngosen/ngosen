# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
from gi.repository import Gtk


def without_auto_capitals(entry):
    """Asks the input method to leave the case as typed, so an abbreviation kg is not saved as Kg."""
    entry.get_delegate().set_input_hints(Gtk.InputHints.LOWERCASE)
    return entry
