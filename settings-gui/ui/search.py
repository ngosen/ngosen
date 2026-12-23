# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Finds settings by the words shown on screen."""

from core.search_words import known_by
from core.text import fold
from qtpy.QtWidgets import QAbstractButton, QCheckBox, QComboBox, QLabel, QRadioButton


def find(pages, query):
    """Returns (text, widget to focus, page, setting key or None) for each matching label.

    Then come the settings known by the words through their choices or usual names.
    """
    words = fold(query).split()
    if not words:
        return []
    found, known, named, behind = {}, {}, {}, {}
    for page in pages:
        widgets = []
        for kind in (QCheckBox, QRadioButton, QLabel):
            widgets += page.findChildren(kind)
        # Another button is found only when it stands in for a setting or names what it opens.
        widgets += [
            b
            for b in page.findChildren(QAbstractButton)
            if (getattr(b, "setting_key", None) or getattr(b, "search_text", None))
            and not isinstance(b, (QCheckBox, QRadioButton))
        ]
        for widget in widgets:
            # A line about a state, not a setting to find.
            if not getattr(widget, "searchable", True):
                continue
            # A page inside another is searched on its own, with its own settings.
            if _page_of(widget, pages) is not page:
                continue
            text = getattr(widget, "search_text", None) or widget.text()
            text = text.replace("&", "").strip().rstrip(":")
            more = getattr(widget, "search_more", "")
            if not text or (len(text) > 80 and not more):
                continue
            buddy = widget.buddy() if isinstance(widget, QLabel) else None
            # A page rebuilt in place still holds its old widgets until the event loop
            # deletes them; the newer one comes later and wins.
            target = buddy or widget
            key = getattr(target, "setting_key", None) or _setting_of(target, page)
            names_setting = key and (buddy or not isinstance(widget, QLabel))
            # Several can lead to one setting: a checkbox names it better than a label
            # naming its group, and a label better than the longer hint.
            rank = (isinstance(widget, QLabel), len(text))
            # A group heading can lead to its only setting, but does not name it.
            own = (not (buddy or isinstance(widget, (QCheckBox, QRadioButton))), *rank)
            if names_setting and ((key, page) not in named or own <= named[(key, page)][0]):
                named[(key, page)] = (own, (text, target, page, key))
            if len(text) <= 80 and all(w in fold(text) for w in words):
                found[(text, page)] = (text, target, page, key)
            elif names_setting and known_by(words, text, key, _choices(target)):
                if (key, page) not in known or rank <= known[(key, page)][0]:
                    known[(key, page)] = (rank, (text, target, page, key))
            # The rest of a hint is behind its link, so the result is the setting's name.
            elif more and key and all(w in fold(f"{text} {more}") for w in words):
                behind[(key, page)] = None
    for place in behind:
        if place in named:
            known.setdefault(place, named[place])
    shown = {(key, page) for _text, _target, page, key in found.values()}
    return [*found.values(), *(k for place, (_rank, k) in known.items() if place not in shown)]


def _choices(target):
    boxes = [target] if isinstance(target, QComboBox) else target.findChildren(QComboBox)
    return [box.itemText(i) for box in boxes for i in range(box.count())]


def _setting_of(widget, page):
    """The only setting inside the closest parent holding any; a label can target a wrapper."""
    controls = getattr(page, "controls", {})
    while widget is not None:
        inside = [
            key
            for key, control in controls.items()
            if control is widget or widget.isAncestorOf(control)
        ]
        if inside:
            return inside[0] if len(inside) == 1 else None
        widget = widget.parentWidget()
    return None


def _page_of(widget, pages):
    while widget is not None and widget not in pages:
        widget = widget.parentWidget()
    return widget
