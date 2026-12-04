# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The per-app page: what it lists, and taking one thing off an app with Undo."""

import os
import shutil
import tempfile
import unittest
from unittest import mock

from core.per_app import MODE, VIM
from qtpy.QtCore import QEvent
from qtpy.QtWidgets import QApplication, QLabel, QPushButton
from support import FakeDBusHandler, app  # noqa: F401
from ui.main_window import NgoSenSettingsWindow

from core import per_app_page

TABLES = {
    "app_rules": [
        {"App": "kate", "Mode": "0"},
        {"App": "kate.desktop", "Mode": "5"},
        {"App": "writer", "Mode": "5"},
    ],
    "app_switches": [{"App": "kitty", "Vietnamese": "False"}],
    "emoji_apps": [{"App": "zalo"}],
    "teencode_apps": [{"App": "zalo"}, {"App": "discord"}],
    "suggest_apps": [],
}


def settle():
    # Rows drawn before are deleted on the event loop, which tests do not run.
    app.sendPostedEvents(None, QEvent.DeferredDelete)


def tables():
    return {name: [dict(row) for row in rows] for name, rows in TABLES.items()}


class PerAppTestCase(unittest.TestCase):
    def setUp(self):
        self.config = tempfile.mkdtemp(prefix="ngosen-per-app-page-")
        self.addCleanup(shutil.rmtree, self.config, ignore_errors=True)
        conf = os.path.join(self.config, "fcitx5", "conf")
        os.makedirs(conf)
        with open(os.path.join(conf, "ngosen-vim-apps.conf"), "w", encoding="utf-8") as f:
            f.write("kate\n")
        patcher = mock.patch.dict(os.environ, {"XDG_CONFIG_HOME": self.config})
        patcher.start()
        self.addCleanup(patcher.stop)


class CoreTest(PerAppTestCase):
    def apps(self, values=None, **configs):
        listing = per_app_page.PerAppList(FakeDBusHandler(sub_configs=configs or tables()))
        self.assertTrue(listing.load(values or {"ToggleScope": "Each app"}))
        return {a.name: items for a, items in listing.apps()}

    def test_two_spellings_with_different_modes_say_which_is_which(self):
        kate = self.apps()["kate"]
        self.assertEqual(kate[0].value, "OFF (kate), Preedit (kate.desktop)")

    def test_vim_mode_has_no_button(self):
        kate = self.apps()["kate"]
        self.assertEqual([i.table for i in kate], [MODE, VIM])
        self.assertEqual([i.removable for i in kate], [True, False])

    def test_remembered_languages_show_only_when_the_switch_is_per_app(self):
        self.assertIn("kitty", self.apps())
        self.assertNotIn("kitty", self.apps({"ToggleScope": "All apps"}))

    def test_the_button_names_the_app_for_screen_readers(self):
        zalo = self.apps()["zalo"]
        self.assertEqual(
            [i.accessible_name for i in zalo],
            ["Turn emoji off in zalo", "Turn teencode off in zalo"],
        )

    def test_the_empty_text_names_the_mode_menu_key(self):
        self.assertIn("Keys page", per_app_page.empty_text({}))
        self.assertIn("Ctrl+`", per_app_page.empty_text({"ModeMenuKey": {"0": "Control+grave"}}))


class QtPageTest(PerAppTestCase):
    def window(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        window.show_page("per-app")
        self.addCleanup(window.close)
        page = window.content_stack.currentWidget()
        return window, page

    def button(self, page, name):
        settle()
        return next(b for b in page.findChildren(QPushButton) if b.accessibleName() == name)

    def texts(self, page):
        settle()
        return [label.text() for label in page.lines.findChildren(QLabel)]

    def test_lists_each_app_once(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        _window, page = self.window(fake)
        names = [t for t in self.texts(page) if ":" not in t]
        self.assertEqual(names, ["discord", "kate", "kitty", "writer", "zalo"])

    def test_turning_teencode_off_leaves_the_rest_and_undoes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        window.show()
        self.button(page, "Turn teencode off in zalo").click()
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "discord"}])
        self.assertEqual(fake.sub_configs["emoji_apps"], [{"App": "zalo"}])
        self.assertEqual(window.message_bar.label.text(), "Teencode is off in zalo.")
        self.assertTrue(window.message_bar.undo_button.isVisibleTo(window))
        window.undo()
        self.assertEqual(fake.sub_configs["teencode_apps"], TABLES["teencode_apps"])
        self.assertIn("Teencode: On", self.texts(page))

    def test_removing_the_mode_takes_both_spellings_and_keeps_vim(self):
        fake = FakeDBusHandler(sub_configs=tables())
        _window, page = self.window(fake)
        self.button(page, "Remove the own mode of kate").click()
        self.assertEqual(fake.sub_configs["app_rules"], [{"App": "writer", "Mode": "5"}])
        self.assertIn("Vim mode: On", self.texts(page))
        self.assertIn("kate", self.texts(page))

    def test_undo_says_what_the_keyboard_set_again(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        self.button(page, "Remove the own mode of writer").click()
        fake.sub_configs["app_rules"].append({"App": "writer", "Mode": "1"})
        window.undo()
        self.assertEqual(
            window.message_bar.label.text(),
            "Not put back in writer: it was set again from the keyboard.",
        )
        self.assertEqual(fake.sub_configs["app_rules"][-1], {"App": "writer", "Mode": "1"})

    def test_forgetting_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        _window, page = self.window(fake)
        with mock.patch("ui.pages.per_app.confirm", return_value=False) as asked:
            self.button(page, "Forget the language of kitty").click()
        asked.assert_called_once()
        self.assertEqual(fake.sub_configs["app_switches"], TABLES["app_switches"])
        with mock.patch("ui.pages.per_app.confirm", return_value=True):
            self.button(page, "Forget the language of kitty").click()
        self.assertEqual(fake.sub_configs["app_switches"], [])

    def test_focus_goes_to_the_next_button_when_a_row_goes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        self.button(page, "Turn teencode off in discord").click()
        focused = QApplication.focusWidget()
        self.assertEqual(focused.accessibleName(), "Remove the own mode of kate")

    def test_a_failed_read_is_not_an_empty_list(self):
        fake = FakeDBusHandler(sub_configs=tables(), failing_tables={"teencode_apps"})
        _window, page = self.window(fake)
        self.assertEqual(self.texts(page), [per_app_page.read_failed_text()])

    def test_the_page_follows_the_keyboard(self):
        os.remove(os.path.join(self.config, "fcitx5", "conf", "ngosen-vim-apps.conf"))
        fake = FakeDBusHandler(sub_configs={})
        window, page = self.window(fake)
        self.assertIn("No app has anything of its own yet", self.texts(page)[0])
        fake.sub_configs["teencode_apps"] = [{"App": "zalo"}]
        window._refresh_statuses()
        self.assertIn("Teencode: On", self.texts(page))

    def test_the_emoji_page_follows_a_change_made_here(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        window.show_page("emoji")
        emoji = window.content_stack.currentWidget()
        self.assertEqual(emoji.words.on_apps, ["zalo"])
        window.show_page("per-app")
        self.button(page, "Turn emoji off in zalo").click()
        window.show_page("emoji")
        self.assertEqual(emoji.words.on_apps, [])
        self.assertFalse(emoji.is_modified())

    def test_app_names_are_not_found_by_search(self):
        _window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        labels = page.lines.findChildren(QLabel)
        self.assertTrue(labels)
        self.assertTrue(all(label.searchable is False for label in labels))


if __name__ == "__main__":
    unittest.main()
