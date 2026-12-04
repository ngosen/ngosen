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
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory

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
        written = []
        write = fake.set_sub_config_list
        fake.set_sub_config_list = lambda *a: written.append(a[:2]) or write(*a)
        self.assertTrue(defaults.restore(fake))
        self.assertIn(("teencode_apps", "Apps"), written)
        self.assertIn(("suggest_apps", "Apps"), written)

    def test_the_warning_says_vim_mode_stays(self):
        self.assertIn("except Vim mode", defaults.warning(_model()))


def _model():
    from core.settings_model import SettingsModel

    model = SettingsModel(FakeDBusHandler())
    model.load()
    return model


def control_of(window, key):
    window._build_all_pages()
    controls = (getattr(p, "control_for", lambda _k: None)(key) for p in window._pages)
    return next(c for c in controls if c is not None)


class QtRestoreDefaultsTest(unittest.TestCase):
    def setUp(self):
        # Reset and Undo must see the same dictionary file.
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        env = mock.patch.dict(os.environ, {"XDG_DATA_HOME": home.name})
        env.start()
        self.addCleanup(env.stop)

    def window(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        app.processEvents()
        return window

    def reset(self, window):
        with mock.patch("ui.main_window.confirm", return_value=True):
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

    def test_the_button_follows_the_last_app_turned_off_on_a_page(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]})
        window = self.window(fake)
        window._build_all_pages()
        page = next(p for p in window._pages if getattr(p, "_teencode", None) is not None)
        page._teencode._turn_off("zalo")
        self.assertFalse(window.btn_reset.isEnabled())

    def test_the_button_sees_emoji_turned_on_while_the_window_was_away(self):
        fake = FakeDBusHandler()
        window = self.window(fake)
        fake.sub_configs["emoji_apps"] = [{"App": "zalo"}]
        self.come_back(window)
        self.assertTrue(window.btn_reset.isEnabled())

    def test_nothing_is_written_without_a_way_back(self):
        fake = FakeDBusHandler({"DdFreeStyle": "False"})
        window = self.window(fake)
        with mock.patch("ui.main_window.settings_snapshot.take", return_value=None):
            self.reset(window)
        self.assertEqual(fake.values["DdFreeStyle"], "False")

    def test_pages_keep_their_controls_when_fcitx5_stops_answering(self):
        fake = FakeDBusHandler()
        window = self.window(fake)
        window.show()
        window._build_all_pages()
        control = control_of(window, "DdFreeStyle")
        errors = []
        fake.get_config = lambda: {}
        with mock.patch("sys.excepthook", lambda *e: errors.append(e)):
            for page in window._pages:
                getattr(page, "load_data", getattr(page, "load_config", lambda: None))()
            app.sendPostedEvents(None, QEvent.DeferredDelete)
            for name in window._page_names:
                window.show_page(name)
                window.resize(window.width() + 7, window.height())
                app.processEvents()
        self.assertEqual(errors, [])
        self.assertIs(control_of(window, "DdFreeStyle"), control)

    def test_pages_wait_for_fcitx5_and_follow_it_when_the_window_comes_back(self):
        from ui.pages.macro_editor import MacroEditorPage

        fake = FakeDBusHandler()
        window = self.window(fake)
        answer = fake.get_config
        fake.get_config = lambda: {}
        window.reload_pages()
        fake.get_config = answer
        fake.sub_configs["ngosen-macro"] = [{"Key": "kg", "Value": "khô gà"}]
        self.come_back(window)
        page = next(p for p in window._pages if isinstance(p, MacroEditorPage))
        self.assertEqual(page.table.rowCount(), 1)

    def test_the_emoji_page_is_not_drawn_twice_after_a_failed_reload(self):
        from ui.pages.emoji_page import EmojiPage

        fake = FakeDBusHandler()
        page = EmojiPage(fake)
        self.addCleanup(page.close)
        rows = page.form.rowCount()
        fake.get_config = lambda: {}
        page.load_data()
        self.assertEqual(page.form.rowCount(), rows)

    def test_a_page_whose_first_read_failed_follows_fcitx5_coming_back(self):
        fake = FakeDBusHandler()
        answer = fake.get_config
        fake.get_config = lambda: {}
        page = DynamicSettingsPage(fake, category=SettingsCategory.GUESSING)
        self.addCleanup(page.close)
        fake.get_config = answer
        page.refresh_status()

    def test_a_change_that_could_not_be_saved_stops_the_reset(self):
        fake = FakeDBusHandler({"DdFreeStyle": "False", "ModernStyle": "False"})
        window = self.window(fake)
        control_of(window, "ModernStyle").setChecked(True)
        fake.set_config = lambda values: False
        self.reset(window)
        self.assertEqual(fake.values["DdFreeStyle"], "False")
        self.assertIn("Could not save", window.message_label.text())

    def test_a_partial_reset_keeps_undo(self):
        fake = FakeDBusHandler({"DdFreeStyle": "False"})
        window = self.window(fake)

        def part_of_it(dbus):
            dbus.set_config({"DdFreeStyle": "True"})
            return False

        with mock.patch("core.defaults.restore", side_effect=part_of_it):
            self.reset(window)
        self.assertIn("Could not restore every default", window.message_label.text())
        self.assertTrue(control_of(window, "DdFreeStyle").isChecked())
        self.assertIsNotNone(window._undo_to)
        window.undo()
        self.assertEqual(fake.values["DdFreeStyle"], "False")


if __name__ == "__main__":
    unittest.main()
