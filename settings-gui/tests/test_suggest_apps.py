# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app, shown
from qtpy.QtCore import QPoint
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import DynamicSettingsPage

from core.suggest_apps import toggle_hint

# isort: on

COUNTS = ["3 words", "5 words", "6 words"]


class SuggestHintTest(unittest.TestCase):
    def test_the_hint_names_the_keys(self):
        self.assertIn("then g", toggle_hint({"0": "grave"}, "g"))
        self.assertIn("Keys page", toggle_hint({}, "g"))


class GuessingPageTest(unittest.TestCase):
    def open(self, fake):
        self.fake = fake
        self.window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(self.window.close)
        self.window.show()
        self.page = self.window.show_page("guessing")
        app.processEvents()

    def test_the_line_names_the_apps_and_shows_them_on_the_per_app_page(self):
        self.open(FakeDBusHandler(sub_configs={"suggest_apps": [{"App": "kate"}]}))
        line = self.page._suggest
        self.assertEqual(line.text.text(), "On in kate")
        per_app = self.window.show_page("per-app")
        self.window.show_page("guessing")
        line.view.click()
        self.assertIs(self.window.content_stack.currentWidget(), per_app)

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.open(FakeDBusHandler())
        line = self.page._suggest
        self.assertEqual(line.text.text(), "Not on in any app.")
        self.fake.sub_configs["suggest_apps"] = [{"App": "writer"}]
        self.page.refresh_status()
        self.assertEqual(line.text.text(), "On in writer")

    def test_the_number_of_suggestions_is_saved(self):
        fake = FakeDBusHandler({"GuessDiacritics": "True"})
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        window._build_all_pages()
        combo = next(
            p.control_for("WordSuggestionCount")
            for p in window._pages
            if isinstance(p, DynamicSettingsPage) and p.control_for("WordSuggestionCount")
        )
        self.assertEqual(combo.currentData(), "5 words")
        self.assertEqual([combo.itemData(i) for i in range(combo.count())], COUNTS)
        combo.setCurrentIndex(0)
        window.save_pending()
        self.assertEqual(fake.values["WordSuggestionCount"], "3 words")

    def test_the_number_of_suggestions_needs_guessing(self):
        self.open(FakeDBusHandler({"GuessDiacritics": "False"}))
        self.assertFalse(shown(self.page.control_for("WordSuggestionCount")))

    def test_the_apps_are_listed_under_the_number_and_learned_under_learning(self):
        self.open(FakeDBusHandler({"GuessDiacritics": "True"}))
        shown = [
            self.page.control_for("KeepAfter"),
            self.page._view_button,
            self.page.control_for("WordSuggestionCount"),
            self.page._suggest,
        ]
        tops = [widget.mapTo(self.page, QPoint(0, 0)).y() for widget in shown]
        self.assertEqual(tops, sorted(tops))


if __name__ == "__main__":
    unittest.main()
