# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The "What's new & tips" page: recent features and typing tips, each with a way to its setting."""

from core.whats_new_content import FEATURES, TIPS
from gi.repository import Adw, Gtk
from i18n import _

from ui_gtk.focus import focus_when_laid_out

# Sidebar pages the tips point at, named as they are in the window.
PAGE_TITLES = {
    "macros": _("Quick typing"),
    "check": _("Check my machine"),
    "per-app": _("Per app"),
}


def tip_text(tip):
    return _(tip.get("gtk_text", tip["text"]))


class WhatsNewPage:
    """open_setting(key) and show_page(name) take the buttons to what they name."""

    def __init__(self, open_setting, show_page):
        self.open_setting = open_setting
        self.show_page = show_page
        self.page = Adw.PreferencesPage(
            title=_("What's new & tips"), icon_name="dialog-information-symbolic"
        )
        newest = FEATURES[0]["version"]
        news = Adw.PreferencesGroup(title=_("New in {}").format(newest))
        for feature in FEATURES:
            if feature["version"] == newest:
                news.add(self._feature_row(feature))
        self.page.add(news)
        tips = Adw.PreferencesGroup(title=_("Tips"))
        self.tip_rows = []
        for tip in TIPS:
            row = Adw.ActionRow(title=tip_text(tip), use_markup=False)
            self._add_button(row, tip["target"])
            self.tip_rows.append(row)
            tips.add(row)
        self.page.add(tips)
        self.page.add(self._earlier(newest))

    def _earlier(self, newest):
        """The versions before the newest, folded so the tips stay near the top."""
        self.earlier = Adw.ExpanderRow(title=_("Earlier versions"))
        version = newest
        for feature in FEATURES:
            if feature["version"] == newest:
                continue
            if feature["version"] != version:
                version = feature["version"]
                title = _("New in {}").format(version)
                self.earlier.add_row(Adw.ActionRow(title=title, css_classes=["heading"]))
            self.earlier.add_row(self._feature_row(feature))
        group = Adw.PreferencesGroup()
        group.add(self.earlier)
        return group

    def _feature_row(self, feature):
        row = Adw.ActionRow(title=_(feature["title"]), subtitle=_(feature["how"]), use_markup=False)
        if feature["example"]:
            row.add_suffix(
                Gtk.Label(
                    label=feature["example"],
                    css_classes=["typed"],
                    valign=Gtk.Align.CENTER,
                    wrap=True,
                    width_chars=12,
                )
            )
        self._add_button(row, feature["target"])
        return row

    def _add_button(self, row, target):
        if target is None:
            return
        kind, name = target
        if kind == "setting":
            button = Gtk.Button(label=_("Open setting"), valign=Gtk.Align.CENTER)
            button.connect("clicked", lambda _b: self.open_setting(name))
        else:
            label = _("Open the {} page").format(PAGE_TITLES[name])
            button = Gtk.Button(label=label, valign=Gtk.Align.CENTER)
            button.connect("clicked", lambda _b: self.show_page(name))
        # A row hands its buttons their narrowest width, so a wrapping label needs a floor.
        label = button.get_child()
        label.set_wrap(True)
        length = len(label.get_text())
        # Half of a long label and a little more: two lines, and no wider than they need.
        label.set_width_chars(min(length, max(12, length // 2 + 2), 15))
        button.target = target
        row.add_suffix(button)

    def show_tips(self):
        # Scrolling follows the focus, so focusing the first tip brings the list into view.
        focus_when_laid_out(self.tip_rows[0])
