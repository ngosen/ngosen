# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Finds settings by the row titles shown on screen."""

from core.search_words import known_by
from core.text import fold
from gi.repository import Adw, Gtk


def find(pages, query):
    """Returns (title, row, page name, setting key or None) for each row whose title matches.

    Then come the settings known by the words through their choices or usual names, then the
    groups whose title matches, each leading to its first row.

    pages is a list of (name, widget); a widget with searchable = False is skipped with
    everything inside it, so lists of the user's own entries do not show up as settings.
    """
    words = fold(query).split()
    if not words:
        return []
    found, known, groups = [], [], []
    for name, widget in pages:
        first_rows = {}
        for row in _rows(widget):
            first_rows.setdefault(_fold_of(row) or row.get_ancestor(Adw.PreferencesGroup), row)
            if not getattr(row, "group_only", False):
                if not _match(found, words, row, row, name):
                    _match_known(known, words, row, name)
        for group, row in first_rows.items():
            if group is not None:
                _match(groups, words, group, row, name)
    found += known
    shown = {(title, name) for title, _row, name, _key in found}
    return found + [g for g in groups if (g[0], g[2]) not in shown]


def _fold_of(row):
    fold = row.get_ancestor(Adw.ExpanderRow)
    return fold if getattr(fold, "folds", False) else None


def _match(found, words, titled, row, name):
    own = None if isinstance(titled, Gtk.Button) else titled.get_title()
    for title in (own, getattr(titled, "search_title", None)):
        title = (title or "").strip().rstrip(":")
        if title and len(title) <= 80 and all(w in fold(title) for w in words):
            found.append((title, row, name, getattr(row, "setting_key", None)))
            return True
    return False


def _match_known(found, words, row, name):
    key = getattr(row, "setting_key", None)
    if key is None or isinstance(row, Gtk.Button):
        return
    model = row.get_model() if isinstance(row, Adw.ComboRow) else None
    choices = [model.get_string(i) for i in range(model.get_n_items())] if model else []
    title = row.get_title().strip().rstrip(":")
    if known_by(words, title, key, choices):
        found.append((title, row, name, key))


def _rows(widget, group=None):
    child = widget.get_first_child()
    while child is not None:
        # A row hidden by its switch is still found, and opens that switch.
        shown = child.get_visible() or getattr(child, "locked", False)
        if shown and getattr(child, "searchable", True):
            # An expander row draws its title with a row of its own inside.
            if isinstance(child, Adw.PreferencesRow) and not getattr(child, "folds", False):
                inner = (
                    group is not None
                    and not hasattr(child, "setting_key")
                    and child.get_title() == group.get_title()
                )
                if not inner:
                    yield child
            elif isinstance(child, Gtk.Button) and getattr(child, "search_title", None):
                # A button that stands in for settings; its own words are not one.
                yield child
            yield from _rows(child, child if isinstance(child, Adw.ExpanderRow) else group)
        child = child.get_next_sibling()
