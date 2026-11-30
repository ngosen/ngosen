# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app
from qtpy.QtWidgets import QLabel, QPushButton
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

from core.suggest_apps import toggle_hint

# isort: on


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


if __name__ == "__main__":
    unittest.main()
