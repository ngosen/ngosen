# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import unittest

# isort: off
import window_display
from fake_fcitx import FakeDBusHandler
import ui_gtk

# isort: on

CAN_RUN = ui_gtk.available() and window_display.can_show()

if CAN_RUN:
    from gi.repository import Adw
    from test_gtk_emoji import _children, _settle
    from test_gtk_window import isolate
    from ui_gtk import window


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkSuggestAppsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(sub_configs={"suggest_apps": [{"App": "kate"}]})
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.window.present()
        _settle()
        self.page = self.window.guessing

    def test_the_line_names_the_apps_and_shows_them_on_the_per_app_page(self):
        line = self.page.suggest
        self.assertEqual(line.row.get_title(), "On in kate")
        self.assertTrue(line.row.get_activatable())
        line.row.emit("activated")
        self.assertEqual(self.window.stack.get_visible_child_name(), "per-app")

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.dbus.sub_configs["suggest_apps"].append({"App": "zalo"})
        self.page.refresh_status()
        self.assertEqual(self.page.suggest.row.get_title(), "On in kate, zalo")

    def test_no_app_leaves_nothing_to_open(self):
        self.dbus.sub_configs["suggest_apps"] = []
        self.page.refresh_status()
        line = self.page.suggest
        self.assertEqual(line.row.get_title(), window._("Not on in any app."))
        self.assertFalse(line.row.get_activatable())

    def test_the_number_of_suggestions_is_above_the_apps(self):
        row = self.page.rows["WordSuggestionCount"]
        self.assertEqual(row.values, ["3 words", "5 words", "6 words"])
        self.assertEqual(row.values[row.get_selected()], "5 words")
        inside = list(_children(self.page.suggest.group))
        self.assertLess(inside.index(row), inside.index(self.page.suggest.list))


if __name__ == "__main__":
    unittest.main()
