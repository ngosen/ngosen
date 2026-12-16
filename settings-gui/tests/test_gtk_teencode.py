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
        self.assertTrue(line.row.get_focusable())
        # What Enter or Space on the focused row does.
        line.row.activate()
        self.assertEqual(self.window.stack.get_visible_child_name(), "modes")
        self.assertEqual(self.window.tabs["per-app"].get_visible_child_name(), "per-app")

    def test_apps_turned_on_from_the_keyboard_show_up(self):
        self.dbus.sub_configs["teencode_apps"].append({"App": "zalo"})
        self.page.refresh_status()
        self.assertEqual(self.page.teencode.row.get_title(), "On in discord, zalo")

    def test_the_line_follows_the_first_and_last_app(self):
        line = self.page.teencode
        self.dbus.sub_configs["teencode_apps"] = []
        self.page.refresh_status()
        self.dbus.sub_configs["teencode_apps"] = [{"App": "zalo"}]
        self.page.refresh_status()
        self.assertTrue(line.row.get_activatable())
        self.assertTrue(line.row.get_focusable())
        self.assertEqual(line.row.get_tooltip_text(), window._("View on the Per app page"))
        line.row.activate()
        self.assertEqual(self.window.stack.get_visible_child_name(), "modes")
        self.assertEqual(self.window.tabs["per-app"].get_visible_child_name(), "per-app")
        self.dbus.sub_configs["teencode_apps"] = []
        self.page.refresh_status()
        self.assertFalse(line.row.get_activatable())
        self.assertFalse(line.row.get_focusable())
        self.assertIsNone(line.row.get_tooltip_text())

    def test_an_empty_line_is_no_tab_stop_and_opens_nothing(self):
        self.dbus.sub_configs["teencode_apps"] = []
        self.page.refresh_status()
        line = self.page.teencode
        self.assertEqual(line.row.get_title(), window._("Not on in any app."))
        self.assertFalse(line.row.get_activatable())
        self.assertFalse(line.row.get_focusable())
        self.assertIsNone(line.row.get_tooltip_text())
        line.row.activate()
        self.assertEqual(self.window.stack.get_visible_child_name(), "typing")


if __name__ == "__main__":
    unittest.main()
