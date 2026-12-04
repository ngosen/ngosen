# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""Restore Defaults forgets what each app has of its own, in the Qt window and the shared core."""

import os
import tempfile
import unittest
from unittest import mock

from qtpy.QtCore import QEvent
from support import FakeDBusHandler, app
from ui.main_window import NgoSenSettingsWindow

from core import defaults

PER_APP = {
    "teencode_apps": [{"App": "zalo"}],
    "suggest_apps": [{"App": "firefox"}],
}
RULE = [{"App": "kate", "Mode": "Preedit"}]


class CoreDefaultsTest(unittest.TestCase):
    def test_teencode_and_suggestions_per_app_are_cleared(self):
        fake = FakeDBusHandler(sub_configs=dict(PER_APP))
        self.assertTrue(defaults.restore(fake))
        self.assertEqual(fake.sub_configs["teencode_apps"], [])
        self.assertEqual(fake.sub_configs["suggest_apps"], [])

    def test_an_older_ngosen_without_those_tables_still_restores(self):
        fake = FakeDBusHandler(absent_tables=("teencode_apps", "suggest_apps"))
        self.assertTrue(defaults.restore(fake))

    def test_the_warning_says_vim_mode_stays(self):
        self.assertIn("except Vim mode", defaults.warning(_model()))


def _model():
    from core.settings_model import SettingsModel

    model = SettingsModel(FakeDBusHandler())
    model.load()
    return model


class QtRestoreDefaultsTest(unittest.TestCase):
    def window(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        app.processEvents()
        return window

    def reset(self, window):
        with (
            tempfile.TemporaryDirectory() as home,
            mock.patch.dict(os.environ, {"XDG_DATA_HOME": home}),
            mock.patch("ui.main_window.confirm", return_value=True),
        ):
            window.on_restore_defaults()
            window.save_pending()

    def come_back(self, window):
        with mock.patch.object(window, "isActiveWindow", return_value=True):
            app.sendEvent(window, QEvent(QEvent.ActivationChange))

    def test_a_mode_picked_after_the_window_opened_is_forgotten(self):
        fake = FakeDBusHandler()
        window = self.window(fake)
        fake.sub_configs["app_rules"] = list(RULE)
        self.reset(window)
        self.assertEqual(fake.sub_configs["app_rules"], [])

    def test_teencode_and_suggestions_per_app_are_cleared_and_undone(self):
        fake = FakeDBusHandler(sub_configs=dict(PER_APP))
        window = self.window(fake)
        self.reset(window)
        self.assertEqual(fake.sub_configs["teencode_apps"], [])
        self.assertEqual(fake.sub_configs["suggest_apps"], [])
        window.undo()
        self.assertEqual(fake.sub_configs["teencode_apps"], PER_APP["teencode_apps"])
        self.assertEqual(fake.sub_configs["suggest_apps"], PER_APP["suggest_apps"])

    def test_the_button_sees_teencode_turned_on_for_an_app(self):
        window = self.window(FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]}))
        self.assertTrue(window.btn_reset.isEnabled())

    def test_the_button_sees_a_mode_picked_while_the_window_was_away(self):
        fake = FakeDBusHandler()
        window = self.window(fake)
        self.assertFalse(window.btn_reset.isEnabled())
        fake.sub_configs["app_rules"] = list(RULE)
        self.come_back(window)
        self.assertTrue(window.btn_reset.isEnabled())

    def test_nothing_is_written_without_a_way_back(self):
        fake = FakeDBusHandler({"DdFreeStyle": "False"})
        window = self.window(fake)
        with mock.patch("ui.main_window.settings_snapshot.take", return_value=None):
            self.reset(window)
        self.assertEqual(fake.values["DdFreeStyle"], "False")

    def test_a_partial_reset_keeps_undo(self):
        fake = FakeDBusHandler({"DdFreeStyle": "False"})
        window = self.window(fake)

        def part_of_it(dbus):
            dbus.set_config({"DdFreeStyle": "True"})
            return False

        with mock.patch("core.defaults.restore", side_effect=part_of_it):
            self.reset(window)
        self.assertIsNotNone(window._undo_to)
        window.undo()
        self.assertEqual(fake.values["DdFreeStyle"], "False")


if __name__ == "__main__":
    unittest.main()
