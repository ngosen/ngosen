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
    from test_gtk_emoji import _settle
    from test_gtk_window import isolate
    from ui_gtk import window


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkTeencodeAppsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "discord"}]})
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.window.present()
        _settle()
        self.page = self.window.typing

    def test_the_line_names_the_apps_and_shows_them_on_the_per_app_page(self):
        line = self.page.teencode
        self.assertEqual(line.row.get_title(), "On in discord")
        self.assertTrue(line.row.get_activatable())
        line.row.emit("activated")
        self.assertEqual(self.window.stack.get_visible_child_name(), "per-app")

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.dbus.sub_configs["teencode_apps"].append({"App": "zalo"})
        self.page.refresh_status()
        self.assertEqual(self.page.teencode.row.get_title(), "On in discord, zalo")

    def test_no_app_leaves_nothing_to_open(self):
        self.dbus.sub_configs["teencode_apps"] = []
        self.page.refresh_status()
        line = self.page.teencode
        self.assertEqual(line.row.get_title(), window._("Not on in any app."))
        self.assertFalse(line.row.get_activatable())


if __name__ == "__main__":
    unittest.main()
