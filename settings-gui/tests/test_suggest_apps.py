# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app, shown
from qtpy.QtCore import QPoint
from qtpy.QtWidgets import QLabel, QPushButton
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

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
        self.page = DynamicSettingsPage(fake, category=SettingsCategory.GUESSING)
        self.addCleanup(self.page.close)
        self.page.show()
        app.processEvents()

    def shown_texts(self):
        labels = self.page._suggest.list.findChildren(QLabel)
        return [label.text() for label in labels if label.isVisible()]

    def test_turn_off_from_the_list(self):
        self.open(FakeDBusHandler(sub_configs={"suggest_apps": [{"App": "kate"}]}))
        self.assertIn("kate", self.shown_texts())
        buttons = [
            b
            for b in self.page._suggest.list.findChildren(QPushButton)
            if b.text() == "Turn off" and b.isVisible()
        ]
        self.assertEqual(len(buttons), 1)
        buttons[0].click()
        app.processEvents()
        self.assertEqual(self.fake.sub_configs["suggest_apps"], [])
        self.assertIn("Not on in any app.", self.shown_texts())

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.open(FakeDBusHandler())
        self.assertIn("Not on in any app.", self.shown_texts())
        self.fake.sub_configs["suggest_apps"] = [{"App": "writer"}]
        self.page.refresh_status()
        app.processEvents()
        self.assertIn("writer", self.shown_texts())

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
            self.page._suggest.list,
        ]
        tops = [widget.mapTo(self.page, QPoint(0, 0)).y() for widget in shown]
        self.assertEqual(tops, sorted(tops))


if __name__ == "__main__":
    unittest.main()
