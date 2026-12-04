# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Finds settings by the row titles shown on screen."""

from core.text import fold
from gi.repository import Adw


def find(pages, query):
    """Returns (title, row, page name, setting key or None) for each row whose title matches.

    pages is a list of (name, widget); a widget with searchable = False is skipped with
    everything inside it, so lists of the user's own entries do not show up as settings.
    """
    words = fold(query).split()
    if not words:
        return []
    found = []
    for name, widget in pages:
        for row in _rows(widget):
            title = row.get_title().strip().rstrip(":")
            if title and len(title) <= 80 and all(w in fold(title) for w in words):
                found.append((title, row, name, getattr(row, "setting_key", None)))
    return found


def _rows(widget, group=None):
    child = widget.get_first_child()
    while child is not None:
        # A row hidden by its switch is still found, and opens that switch.
        shown = child.get_visible() or getattr(child, "locked", False)
        if shown and getattr(child, "searchable", True):
            # An expander row draws its title with a row of its own inside.
            if isinstance(child, Adw.PreferencesRow):
                inner = group is not None and child.get_title() == group.get_title()
                if not inner:
                    yield child
            yield from _rows(child, child if isinstance(child, Adw.ExpanderRow) else group)
        child = child.get_next_sibling()
