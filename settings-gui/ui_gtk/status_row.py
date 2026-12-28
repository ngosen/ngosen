# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""A row saying why what a page holds is not in use right now."""

from core.catalog import SettingsCategory
from gi.repository import Adw

from core import page_status


def status_row():
    row = Adw.ActionRow(use_markup=False, css_classes=["dim-label"], visible=False)
    # It explains a state; search should not offer it as a setting.
    row.searchable = False
    return row


def show_status(row, text):
    row.set_title(text)
    row.set_visible(bool(text))


def show_refusal(entry, note, error):
    """Marks what is typed in the entry as refused, with the reason in the row under it."""
    for widget in (entry, note):
        if error:
            widget.add_css_class("error")
        else:
            widget.remove_css_class("error")
    show_status(note, error)


def refusal_row():
    row = status_row()
    row.remove_css_class("dim-label")
    return row


def bian_group(model, category):
    """A group holding the row about BiAn, and the row."""
    row = status_row()
    group = Adw.PreferencesGroup()
    group.add(row)
    show_bian(group, row, model, category)
    return group, row


def show_bian(group, row, model, category):
    own = category == SettingsCategory.BIAN
    show_status(
        row, page_status.bian_notes(model) if own else page_status.bian_line(model, category)
    )
    # A group whose only row is hidden still draws an empty frame.
    group.set_visible(row.get_visible())


def older_fcitx_group(model, category):
    """A group holding the older-fcitx5 row, and the row."""
    row = status_row()
    show_status(row, page_status.older_fcitx_line(model, category))
    # A group whose only row is hidden still draws an empty frame at the top of the page.
    group = Adw.PreferencesGroup(visible=row.get_visible())
    group.add(row)
    return group, row
