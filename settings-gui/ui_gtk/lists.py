# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""List boxes: the sidebar's, and what a page's list shows with no row in it."""

from gi.repository import Gtk


class PageList(Gtk.ListBox):
    """The pages of the window, passed with one Tab; the arrow keys move between them."""

    def __init__(self):
        super().__init__(css_classes=["navigation-sidebar"])

    def do_focus(self, direction):
        # GtkListBox stops at each row and selects it. Its tab-behavior needs GTK 4.18.
        tab = direction in (Gtk.DirectionType.TAB_FORWARD, Gtk.DirectionType.TAB_BACKWARD)
        if tab and self.get_focus_child() is not None:
            return False
        return Gtk.ListBox.do_focus(self, direction)


def add_empty_line(box):
    """Returns the label shown in place of the rows, for the page to fill in."""
    line = Gtk.Label(wrap=True, margin_top=12, margin_bottom=12, css_classes=["dim-label"])
    box.set_placeholder(line)
    return line


def clear(box):
    """remove_all() would take the empty line away with the rows."""
    while (row := box.get_row_at_index(0)) is not None:
        box.remove(row)
