# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
from support import FakeDBusHandler, app
from qtpy.QtCore import Qt
from ui.main_window import NgoSenSettingsWindow

from core.teencode_apps import toggle_hint

# isort: on


class TeencodeAppsTest(unittest.TestCase):
    def test_the_hint_names_the_keys_or_where_to_set_them(self):
        self.assertIn("press ` then t", toggle_hint({"0": "grave"}, "True"))
        self.assertIn("Modes page", toggle_hint({}, "True"))
        self.assertIn("Modes page", toggle_hint({"0": "grave"}, "False"))


class TypingPageTest(unittest.TestCase):
    def open(self, fake):
        self.fake = fake
        self.window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(self.window.close)
        self.window.show()
        self.page = self.window.show_page("typing")
        app.processEvents()

    def test_the_line_names_the_apps_and_shows_them_on_the_per_app_page(self):
        self.open(FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "discord"}]}))
        line = self.page._teencode
        self.assertEqual(line.text.text(), "On in discord")
        per_app = self.window.show_page("per-app")
        self.window.show_page("typing")
        line.view.click()
        self.assertIs(self.window.content_stack.currentWidget().currentWidget(), per_app)

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.open(FakeDBusHandler())
        line = self.page._teencode
        self.assertEqual(line.text.text(), "Not on in any app.")
        self.assertFalse(line.view.isVisibleTo(line))
        height = line.sizeHint().height()
        self.fake.sub_configs["teencode_apps"] = [{"App": "zalo"}]
        self.page.refresh_status()
        self.assertEqual(line.text.text(), "On in zalo")
        self.assertTrue(line.view.isVisibleTo(line))
        self.assertEqual(line.sizeHint().height(), height)

    def test_an_app_name_is_not_read_as_markup(self):
        self.open(FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "<b>x</b>"}]}))
        self.assertEqual(self.page._teencode.text.textFormat(), Qt.PlainText)


if __name__ == "__main__":
    unittest.main()
