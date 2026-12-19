# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app
from core.text import fold
from qtpy.QtWidgets import QCheckBox, QComboBox, QPushButton, QTabWidget
from ui.components import SingleKeyCaptureWidget
from ui.main_window import NgoSenSettingsWindow

# isort: on


class FoldTest(unittest.TestCase):
    def test_drops_vietnamese_marks(self):
        self.assertEqual(fold("Kiểm tra CHÍNH TẢ"), "kiem tra chinh ta")
        self.assertEqual(fold("Đổi chế độ"), "doi che do")


class SearchTest(unittest.TestCase):
    def setUp(self):
        self.window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.window.show()
        app.processEvents()
        self.addCleanup(self.window.close)

    def results(self):
        box = self.window.search_results
        return [box.item(r).text() for r in range(box.count())]

    def open_result(self, starts_with):
        box = self.window.search_results
        row = next(r for r in range(box.count()) if box.item(r).text().startswith(starts_with))
        box.setCurrentRow(row)
        self.window.open_search_result(box.item(row))

    def test_finds_a_setting_and_names_its_page(self):
        self.window.search_field.setText("instead of")
        self.assertIn("Use oà, uý (Instead Of òa, úy) — Typing", self.results())
        self.assertTrue(self.window.search_results.isVisible())
        self.assertFalse(self.window.sidebar.isVisible())

    def test_opening_a_result_shows_its_tab(self):
        self.window.search_field.setText("custom keymap")
        self.open_result("Custom Keymap")
        self.assertEqual(self.window.sidebar.currentItem().text(), "Keys")
        tabs = self.window.content_stack.currentWidget()
        self.assertIsInstance(tabs, QTabWidget)
        self.assertEqual(tabs.tabText(tabs.currentIndex()), "Keymap")
        self.assertEqual(self.window.search_field.text(), "")
        self.assertTrue(self.window.sidebar.isVisible())

    def test_a_group_name_opens_its_first_setting(self):
        self.window.search_field.setText("typing keys")
        self.open_result("Typing keys")
        self.assertEqual(self.window.sidebar.currentItem().text(), "Quick typing")
        self.assertIsInstance(self.window.focusWidget(), QComboBox)

    def test_open_setting_reaches_the_macro_and_mode_settings(self):
        for key, widget_type in (
            ("EnableMacro", QCheckBox),
            ("TimeFormat", QComboBox),
            ("ShowModeSen", QCheckBox),
            ("ShortcutSen", SingleKeyCaptureWidget),
        ):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertIsInstance(self.window.focusWidget(), widget_type, key)

    def test_settings_split_between_typing_and_quick_typing_open_on_their_page(self):
        for key, page in (
            ("W2U", "Quick typing"),
            ("BracketTransform", "Quick typing"),
            ("ShortTelexFinals", "Quick typing"),
            ("DoubleSpaceToPeriod", "Quick typing"),
            ("DoubleHyphenToEmDash", "Quick typing"),
            ("AutoCapitalizeAfterPunctuation", "Quick typing"),
            ("RawWordAfterSlash", "Typing"),
            ("LockWordModifier", "Typing"),
        ):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.sidebar.currentItem().text(), page, key)

    def test_the_macro_button_opens_the_macro_list(self):
        page = self.window.show_page("quick")
        button = next(
            b for b in page.findChildren(QPushButton) if b.text() == "Open the macro list…"
        )
        button.click()
        self.assertEqual(self.window.sidebar.currentItem().text(), "Macros & Dictionary")

    def test_searching_macros_skips_the_link_to_them(self):
        self.window.search_field.setText("macro")
        self.assertTrue(self.results())
        self.assertEqual([r for r in self.results() if r.endswith("— Quick typing")], [])

    def test_guessing_settings_open_on_their_own_page(self):
        for key in ("GuessDiacritics", "FixTypos"):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.sidebar.currentItem().text(), "Word guessing", key)

    def test_a_mode_key_found_by_name_gets_the_focus(self):
        self.window.search_field.setText("shortcut for sen")
        self.open_result("Shortcut for Sen")
        self.assertIsInstance(self.window.focusWidget(), SingleKeyCaptureWidget)

    def test_no_match_says_so(self):
        self.window.search_field.setText("zzzz")
        self.assertEqual(self.results(), ["No settings found"])


if __name__ == "__main__":
    unittest.main()
