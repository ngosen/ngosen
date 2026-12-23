# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""List boxes that say so when they have no row to show."""

from gi.repository import Gtk


def add_empty_line(box, text):
    """Returns the label shown in place of the rows."""
    line = Gtk.Label(
        label=text, wrap=True, margin_top=12, margin_bottom=12, css_classes=["dim-label"]
    )
    box.set_placeholder(line)
    return line


def clear(box):
    """remove_all() would take the empty line away with the rows."""
    while (row := box.get_row_at_index(0)) is not None:
        box.remove(row)
