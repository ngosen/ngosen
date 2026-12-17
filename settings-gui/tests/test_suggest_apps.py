# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app, shown
from qtpy.QtCore import QPoint
from qtpy.QtWidgets import QCheckBox, QLabel
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import DynamicSettingsPage

from core.suggest_apps import toggle_hint

# isort: on


class SuggestHintTest(unittest.TestCase):
    def test_the_hint_names_the_keys(self):
        self.assertIn("then g", toggle_hint({"0": "grave"}, "g"))
        self.assertIn("Modes page", toggle_hint({}, "g"))

    def test_the_hint_says_how_to_type_a_semicolon(self):
        self.assertIn("tap Shift first", toggle_hint({"0": "grave"}, "g", "Shift"))
        self.assertIn("press Esc first", toggle_hint({"0": "grave"}, "g", "Disabled"))
        self.assertNotIn("{semicolon}", toggle_hint({"0": "grave"}, "g", "Ctrl"))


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
        self.assertIs(self.window.content_stack.currentWidget().currentWidget(), per_app)

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.open(FakeDBusHandler())
        line = self.page._suggest
        self.assertEqual(line.text.text(), "Not on in any app.")
        self.fake.sub_configs["suggest_apps"] = [{"App": "writer"}]
        self.page.refresh_status()
        self.assertEqual(line.text.text(), "On in writer")

    def test_phrase_suggestions_are_saved(self):
        fake = FakeDBusHandler({"GuessDiacritics": "True"})
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        window._build_all_pages()
        switch = next(
            p.control_for("PhraseSuggestions")
            for p in window._pages
            if isinstance(p, DynamicSettingsPage) and p.control_for("PhraseSuggestions")
        )
        self.assertIsInstance(switch, QCheckBox)
        self.assertTrue(switch.isChecked())
        switch.click()
        window.save_pending()
        self.assertEqual(fake.values["PhraseSuggestions"], "False")

    def test_phrase_suggestions_need_guessing_fixing_or_learning(self):
        off = {"GuessDiacritics": "False", "FixTypos": "False"}
        self.open(FakeDBusHandler({**off, "LearnDiacritics": "False"}))
        self.assertFalse(shown(self.page.control_for("PhraseSuggestions")))
        self.open(FakeDBusHandler({**off, "LearnDiacritics": "True"}))
        self.assertTrue(shown(self.page.control_for("PhraseSuggestions")))
        self.open(FakeDBusHandler({"GuessDiacritics": "False", "FixTypos": "True"}))
        self.assertTrue(shown(self.page.control_for("PhraseSuggestions")))

    def test_the_group_is_named_once(self):
        self.open(FakeDBusHandler({"GuessDiacritics": "True"}))
        names = [label.text() for label in self.page.findChildren(QLabel)]
        self.assertEqual(names.count("Word suggestions:"), 1)

    def test_the_apps_are_listed_under_phrases_and_learned_under_learning(self):
        self.open(FakeDBusHandler({"GuessDiacritics": "True"}))
        shown = [
            self.page.control_for("LearnDiacritics"),
            self.page._view_button,
            self.page.control_for("PhraseSuggestions"),
            self.page._suggest,
        ]
        tops = [widget.mapTo(self.page, QPoint(0, 0)).y() for widget in shown]
        self.assertEqual(tops, sorted(tops))


if __name__ == "__main__":
    unittest.main()
