# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest
from unittest import mock

# isort: off
from support import FakeDBusHandler, app
from core.text import fold
from qtpy.QtCore import QEvent, QPoint, Qt
from qtpy.QtWidgets import QApplication, QCheckBox, QComboBox, QScrollArea, QTabWidget
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import GroupHeader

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

    def test_a_quick_typing_setting_is_found_once(self):
        self.window.search_field.setText("typing keys")
        self.assertEqual(
            [r for r in self.results() if r.startswith("Typing keys")],
            ["Typing keys — Quick typing"],
        )

    def test_the_chat_offer_is_found_by_its_name(self):
        self.window.search_field.setText("built-in chat")
        self.open_result("Built-in chat abbreviations")
        self.assertIs(self.window.focusWidget(), self.window.show_page("quick").chat_offer_button)

    def test_the_rest_of_a_hint_finds_its_setting(self):
        self.window.search_field.setText("phone keyboards")
        self.assertEqual(len(self.results()), 1)
        self.assertTrue(self.results()[0].startswith("Fix"), self.results())
        # The setting's own name, not the heading of a group it is alone in.
        self.window.search_field.setText("tôi thay pin")
        self.assertFalse(
            [r for r in self.results() if r.startswith("Fixing words")], self.results()
        )
        self.window.search_field.setText("address bars")
        self.open_result("Capitalize the start of a line")
        self.assertEqual(self.window.focusWidget().text(), "Capitalize the start of a line")

    def test_a_group_name_opens_its_folded_group(self):
        self.window.search_field.setText("fixing words")
        self.open_result("Fixing words")
        page = self.window.show_page("advanced")
        self.assertIs(self.window.focusWidget(), page.control_for("GuessDiacritics"))
        self.assertTrue(page.control_for("GuessDiacritics").isVisible())

    def test_a_group_that_opens_pages_is_found_and_opens(self):
        self.window.search_field.setText("dictionary and keymap")
        self.open_result("Dictionary and keymap")
        page = self.window.show_page("advanced")
        header = next(
            h for h in page.findChildren(GroupHeader) if h.accessibleName().startswith("Dictionary")
        )
        self.assertTrue(header.isChecked())

    def test_a_group_without_a_control_to_focus_still_opens(self):
        self.window.search_field.setText("mode and")
        self.open_result("Mode and charset")
        page = self.window.show_page("advanced")
        header = next(
            h for h in page.findChildren(GroupHeader) if h.accessibleName().startswith("Mode")
        )
        self.assertTrue(header.isChecked())

    def test_a_late_scroll_to_a_deleted_setting_does_nothing(self):
        page = self.window.show_page("advanced")
        target = page.control_for("OutputCharset")
        with mock.patch("sys.excepthook") as hook:
            self.window.reveal(target, page)
            page.load_config()
            QApplication.sendPostedEvents(None, QEvent.DeferredDelete)
            for _ in range(3):
                app.processEvents()
        hook.assert_not_called()

    def test_a_setting_in_a_folded_group_is_scrolled_into_view(self):
        self.window.resize(750, 500)
        app.processEvents()
        self.window.search_field.setText("keep the word as typed")
        self.open_result("Tap Ctrl to keep the word as typed")
        for _ in range(5):
            app.processEvents()
        target = self.window.focusWidget()
        parent = target.parentWidget()
        while not isinstance(parent, QScrollArea):
            parent = parent.parentWidget()
        top = target.mapTo(parent.viewport(), QPoint(0, 0)).y()
        self.assertGreaterEqual(top, 0)
        self.assertLessEqual(top + target.height(), parent.viewport().height())

    def test_finds_a_setting_and_names_its_page(self):
        self.window.search_field.setText("restore invalid")
        self.assertIn("Auto Restore Invalid Words — Advanced", self.results())
        self.assertTrue(self.window.search_results.isVisible())
        self.assertFalse(self.window.sidebar.isVisible())

    def test_opening_a_result_shows_its_tab(self):
        self.window.search_field.setText("custom keymap")
        self.open_result("Custom Keymap")
        self.assertEqual(self.window.sidebar.currentItem().text(), "Dictionary & keymap")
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
            ("ToggleScope", QComboBox),
        ):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertIsInstance(self.window.focusWidget(), widget_type, key)

    def test_settings_split_between_typing_and_quick_typing_open_on_their_page(self):
        for key, page in (
            ("W2U", "Quick typing"),
            ("BracketTransform", "Quick typing"),
            ("ShortFinals", "Quick typing"),
            ("DoubleSpaceToPeriod", "Quick typing"),
            ("DoubleHyphenToEmDash", "Advanced"),
            ("AutoCapitalizeAfterPunctuation", "Quick typing"),
            ("LockWordModifier", "Advanced"),
            ("ToggleKey", "Typing"),
        ):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.sidebar.currentItem().text(), page, key)

    def test_the_macros_are_on_the_quick_typing_page(self):
        page = self.window.show_page("macros")
        self.assertEqual(self.window.sidebar.currentItem().text(), "Quick typing")
        self.assertIs(page, self.window.show_page("quick"))

    def test_each_macro_switch_is_found_once_on_quick_typing(self):
        self.window.search_field.setText("macro")
        found = [r for r in self.results() if r.startswith("Enable Macro")]
        self.assertEqual(found, ["Enable Macro — Quick typing"])

    def test_guessing_settings_open_on_their_page(self):
        for key, page in (("GuessDiacritics", "Advanced"), ("FixTypos", "Typing")):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.sidebar.currentItem().text(), page, key)

    def test_the_names_of_the_removed_switches_lead_to_the_per_app_page(self):
        for query in ("show teencode", "show vim mode", "show latex symbols"):
            self.window.search_field.setText(query)
            self.open_result("Show Teencode, Vim mode")
            self.assertEqual(self.window.sidebar.currentItem().text(), "Per app", query)

    def test_the_keys_of_the_per_app_page_open_there(self):
        for key in ("ModeMenuKey", "ToggleScope"):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.sidebar.currentItem().text(), "Per app", key)

    def test_a_setting_is_found_by_its_choices_and_usual_names(self):
        for query, key in (
            ("vni", "InputMethod"),
            ("tcvn3", "OutputCharset"),
            ("spelling", "AutoNonVnRestore"),
            ("tự khôi phục từ gõ sai", "AutoNonVnRestore"),
            ("sửa chữ gõ sai", "FixTypos"),
            ("preedit", "Mode"),
        ):
            with self.subTest(query=query):
                self.window.search_field.setText(query)
                box = self.window.search_results
                found = [box.item(r).data(Qt.UserRole) for r in range(box.count())]
                self.assertIn(key, [f[2] for f in found if f])
        self.window.search_field.setText("ctrl+shift")
        self.assertEqual(self.results(), ["Switch Between English and Vietnamese — Typing"])
        self.window.search_field.setText("spelling")
        self.assertIn("Fix mistyped words — Typing", self.results())
        # Most lists hold it, so it would find nearly every setting.
        self.window.search_field.setText("disabled")
        self.assertFalse(any(r.startswith("Type w") for r in self.results()), self.results())

    def test_no_match_says_so(self):
        self.window.search_field.setText("zzzz")
        self.assertEqual(self.results(), ["No settings found"])


if __name__ == "__main__":
    unittest.main()
