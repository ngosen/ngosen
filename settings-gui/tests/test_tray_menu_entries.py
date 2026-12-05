# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The tray menu checkboxes sit closed under one row on the Qt Appearance page."""

import unittest

from core.catalog import MENU_ENTRIES
from fake_fcitx import OlderFcitx
from qtpy.QtCore import QPoint
from qtpy.QtWidgets import QScrollArea
from support import FakeDBusHandler, app, shown
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory


class QtTrayMenuEntriesTest(unittest.TestCase):
    def page(self, values=None):
        page = DynamicSettingsPage(FakeDBusHandler(values), category=SettingsCategory.APPEARANCE)
        self.addCleanup(page.close)
        return page

    def window(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler({"ShowMenuMacro": "False"}))
        window.show()
        self.addCleanup(window.close)
        app.processEvents()
        window._build_all_pages()
        return window

    def test_the_entries_start_closed_under_a_count(self):
        page = self.page({"ShowMenuMacro": "False"})
        self.assertFalse(any(shown(page.control_for(key)) for key in MENU_ENTRIES))
        self.assertTrue(shown(page._menu_toggle))
        self.assertEqual(page._menu_toggle.text(), "6 of 7 entries")

    def test_an_older_ngosen_without_the_entries_gets_no_group(self):
        page = DynamicSettingsPage(
            OlderFcitx(missing=tuple(MENU_ENTRIES)), category=SettingsCategory.APPEARANCE
        )
        self.addCleanup(page.close)
        self.assertIsNone(page._menu_toggle)

    def test_the_count_follows_a_checkbox(self):
        page = self.page()
        page._menu_toggle.click()
        self.assertTrue(all(shown(page.control_for(key)) for key in MENU_ENTRIES))
        page.control_for("ShowMenuCharset").setChecked(False)
        self.assertEqual(page._menu_toggle.text(), "6 of 7 entries")

    def test_a_search_result_opens_the_entries(self):
        window = self.window()
        window.search_field.setText("Capitalize Macro")
        box = window.search_results
        found = [box.item(r) for r in range(box.count())]
        item = next(i for i in found if i.data(0x0100)[2] == "ShowMenuCapitalizeMacro")
        window.open_search_result(item)
        page = next(
            p
            for p in window._pages
            if getattr(p, "control_for", lambda _k: None)("ShowMenuCapitalizeMacro")
        )
        self.assertIs(window.focusWidget(), page.control_for("ShowMenuCapitalizeMacro"))
        self.assertTrue(shown(page.control_for("ShowMenuCapitalizeMacro")))

    def test_opening_an_entry_opens_the_entries(self):
        window = self.window()
        self.assertTrue(window.open_setting("ShowMenuDictionary"))
        page = next(
            p
            for p in window._pages
            if getattr(p, "control_for", lambda _k: None)("ShowMenuDictionary")
        )
        self.assertTrue(shown(page.control_for("ShowMenuDictionary")))
        self.assertIs(window.focusWidget(), page.control_for("ShowMenuDictionary"))

    def test_an_opened_entry_is_scrolled_into_view(self):
        window = self.window()
        window.resize(750, 500)
        app.processEvents()
        self.assertTrue(window.open_setting("ShowMenuDictionary"))
        app.processEvents()
        control = next(
            p
            for p in window._pages
            if getattr(p, "control_for", lambda _k: None)("ShowMenuDictionary")
        ).control_for("ShowMenuDictionary")
        viewport = control.parentWidget()
        while not isinstance(viewport.parentWidget(), QScrollArea):
            viewport = viewport.parentWidget()
        viewport = viewport.parentWidget().viewport()
        top = control.mapTo(viewport, QPoint(0, 0)).y()
        self.assertGreaterEqual(top, 0)
        self.assertLessEqual(top + control.height(), viewport.height())


if __name__ == "__main__":
    unittest.main()
