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
from qtpy.QtCore import QEvent, QPoint
from qtpy.QtWidgets import QApplication, QLabel, QPushButton
from support import FakeDBusHandler, app  # noqa: F401
from ui import search
from ui.main_window import NgoSenSettingsWindow

from core import per_app_page

TABLES = {
    "app_rules": [
        {"App": "kate", "Mode": "0"},
        {"App": "kate.desktop", "Mode": "5"},
        {"App": "writer", "Mode": "5"},
    ],
    "app_switches": [{"App": "kitty", "Vietnamese": "False"}],
    "teencode_apps": [{"App": "zalo"}, {"App": "discord"}],
    "vim_apps": [{"App": "kate"}],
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

    def test_vim_mode_has_no_button_while_an_older_ngosen_runs(self):
        kate = self.apps()["kate"]
        self.assertEqual([i.table for i in kate], [MODE, VIM])
        self.assertEqual([i.removable for i in kate], [True, True])
        os.makedirs(os.path.join(self.config, "fcitx5", "conf"))
        with open(os.path.join(self.config, "fcitx5", "conf", "ngosen-vim-apps.conf"), "w") as f:
            f.write("kate\n")
        older = FakeDBusHandler(sub_configs=tables(), absent_tables=(VIM,))
        listing = per_app_page.PerAppList(older)
        self.assertTrue(listing.load({"ToggleScope": "Each app"}))
        kate = {a.name: items for a, items in listing.apps()}["kate"]
        self.assertEqual([i.removable for i in kate], [True, False])

    def test_remembered_languages_show_only_when_the_switch_is_per_app(self):
        self.assertIn("kitty", self.apps())
        self.assertNotIn("kitty", self.apps({"ToggleScope": "All apps"}))

    def test_an_older_ngosen_without_the_switch_setting_remembers_per_app(self):
        listing = per_app_page.PerAppList(FakeDBusHandler(sub_configs=tables()))
        self.assertTrue(listing.load({"ModeMenuKey": {}}))
        self.assertIn("kitty", [a.name for a, _items in listing.apps()])

    def test_the_button_names_the_app_for_screen_readers(self):
        zalo = self.apps()["zalo"]
        self.assertEqual([i.accessible_name for i in zalo], ["Turn off teencode in zalo"])

    def test_a_line_names_up_to_three_apps_and_counts_more(self):
        self.assertEqual(per_app_page.apps_on_text([]), "Not on in any app.")
        self.assertEqual(per_app_page.apps_on_text(["a", "b", "c"]), "On in a, b, c")
        self.assertEqual(per_app_page.apps_on_text(["a", "b", "c", "d"]), "On in 4 apps")

    def test_a_line_counts_an_app_once_under_both_spellings(self):
        apps = ["discord", "firefox", "firefox.desktop", "kate"]
        self.assertEqual(per_app_page.apps_on_text(apps), "On in discord, firefox, kate")
        self.assertEqual(per_app_page.apps_on_text(["zalo.desktop"]), "On in zalo.desktop")

    def test_a_line_counts_an_app_once_with_and_without_the_ibus_prefix(self):
        apps = ["gtk3-im:org.mozilla.firefox", "org.mozilla.firefox"]
        self.assertEqual(per_app_page.apps_on_text(apps), "On in org.mozilla.firefox")
        self.assertEqual(per_app_page.apps_on_text(["gtk3-im:kate"]), "On in kate")

    def test_the_empty_text_names_the_mode_menu_key(self):
        self.assertIn("Advanced page", per_app_page.empty_text({}))
        self.assertIn("Ctrl+`", per_app_page.empty_text({"ModeMenuKey": {"0": "Control+grave"}}))


class QtPageTest(PerAppTestCase):
    def window(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        page = window.show_page("per-app")
        self.addCleanup(window.close)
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
        self.button(page, "Turn off teencode in zalo").click()
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "discord"}])
        self.assertEqual(window.message_bar.label.text(), "Teencode is off in zalo.")
        self.assertTrue(window.message_bar.undo_button.isVisibleTo(window))
        window.undo()
        self.assertEqual(fake.sub_configs["teencode_apps"], TABLES["teencode_apps"])
        self.assertIn("Teencode: On", self.texts(page))

    def test_removing_the_mode_takes_both_spellings_and_keeps_vim(self):
        fake = FakeDBusHandler(sub_configs=tables())
        _window, page = self.window(fake)
        self.button(page, "Remove own mode of kate").click()
        self.assertEqual(fake.sub_configs["app_rules"], [{"App": "writer", "Mode": "5"}])
        self.assertIn("Vim mode: On", self.texts(page))
        self.assertIn("kate", self.texts(page))

    def test_undo_says_what_the_keyboard_set_again(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        self.button(page, "Remove own mode of writer").click()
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
        self.button(page, "Turn off teencode in discord").click()
        focused = QApplication.focusWidget()
        self.assertEqual(focused.accessibleName(), "Remove own mode of kate")

    def test_a_failed_read_is_not_an_empty_list(self):
        fake = FakeDBusHandler(sub_configs=tables(), failing_tables={"teencode_apps"})
        _window, page = self.window(fake)
        self.assertEqual(self.texts(page), [per_app_page.read_failed_text()])

    def test_the_page_follows_the_keyboard(self):
        fake = FakeDBusHandler(sub_configs={})
        window, page = self.window(fake)
        self.assertIn("No app has anything of its own yet", self.texts(page)[0])
        fake.sub_configs["teencode_apps"] = [{"App": "zalo"}]
        window._refresh_statuses()
        self.assertIn("Teencode: On", self.texts(page))

    def test_the_buttons_follow_a_newer_ngosen_started_meanwhile(self):
        os.makedirs(os.path.join(self.config, "fcitx5", "conf"))
        with open(os.path.join(self.config, "fcitx5", "conf", "ngosen-vim-apps.conf"), "w") as f:
            f.write("kate\n")
        fake = FakeDBusHandler(sub_configs={VIM: [{"App": "kate"}]}, absent_tables=(VIM,))
        window, page = self.window(fake)
        self.assertEqual(page._buttons, [[]])
        fake.absent_tables.clear()
        window._refresh_statuses()
        self.assertEqual([table for _k, table, _b in page._buttons[0]], [VIM])

    def test_app_names_are_not_found_by_search(self):
        _window, page = self.window(FakeDBusHandler(sub_configs=tables()))
        settle()
        self.assertEqual(search.find([page], "zalo"), [])
        self.assertTrue(search.find([page], "Per app"))

    def test_a_button_acts_on_the_app_as_fcitx5_holds_it_when_clicked(self):
        fake = FakeDBusHandler(sub_configs=tables())
        _window, page = self.window(fake)
        fake.sub_configs["app_rules"].append({"App": "writer.desktop", "Mode": "5"})
        self.button(page, "Remove own mode of writer").click()
        self.assertEqual(fake.sub_configs["app_rules"], TABLES["app_rules"][:2])

    def test_the_last_language_is_asked_about_as_fcitx5_holds_it_when_clicked(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"].append({"App": "writer", "Vietnamese": "True"})
        _window, page = self.window(fake)
        fake.sub_configs["app_switches"].pop()
        with mock.patch("ui.pages.per_app.confirm", return_value=False) as asked:
            self.button(page, "Forget the language of kitty").click()
        asked.assert_called_once()
        self.assertEqual(fake.sub_configs["app_switches"], TABLES["app_switches"])

    def test_defaults_follow_a_change_made_here(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]})
        window, page = self.window(fake)
        window._check_all_pages()
        self.assertTrue(window.btn_reset.isEnabled())
        self.button(page, "Turn off teencode in zalo").click()
        self.assertFalse(window.btn_reset.isEnabled())

    def test_undo_here_leaves_another_change_waiting_to_save(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        self.button(page, "Turn off teencode in zalo").click()
        window._save_timer.start()
        window.undo()
        self.assertTrue(window._save_timer.isActive())

    def test_focus_stays_on_its_button_when_another_app_changes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        self.button(page, "Turn off teencode in zalo").setFocus()
        fake.sub_configs["teencode_apps"].append({"App": "anki"})
        window._refresh_statuses()
        self.assertEqual(QApplication.focusWidget().accessibleName(), "Turn off teencode in zalo")

    def test_focus_follows_the_app_after_the_dialog(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["teencode_apps"].append({"App": "kitty"})
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)

        def redraw_meanwhile(*_args):
            fake.sub_configs["teencode_apps"].append({"App": "anki"})
            window._refresh_statuses()
            return True

        with mock.patch("ui.pages.per_app.confirm", side_effect=redraw_meanwhile):
            self.button(page, "Forget the language of kitty").click()
        self.assertEqual(QApplication.focusWidget().accessibleName(), "Turn off teencode in kitty")

    def test_a_language_hidden_by_all_apps_is_not_forgotten(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"].append({"App": "writer", "Vietnamese": "True"})
        _window, page = self.window(fake)
        fake.values["ToggleScope"] = "All apps"
        self.button(page, "Forget the language of kitty").click()
        self.assertEqual(len(fake.sub_configs["app_switches"]), 2)

    def test_forget_waits_for_a_fresh_read_of_the_switch(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"].append({"App": "writer", "Vietnamese": "True"})
        _window, page = self.window(fake)
        button = self.button(page, "Forget the language of kitty")
        with mock.patch.object(fake, "get_config", return_value=None):
            button.click()
        self.assertEqual(len(fake.sub_configs["app_switches"]), 2)

    def test_cancel_keeps_focus_on_the_app(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["teencode_apps"].append({"App": "kitty"})
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)

        def redraw_meanwhile(*_args):
            fake.values["ToggleScope"] = "All apps"
            fake.sub_configs["teencode_apps"].append({"App": "anki"})
            window._refresh_statuses()
            return False

        with mock.patch("ui.pages.per_app.confirm", side_effect=redraw_meanwhile):
            self.button(page, "Forget the language of kitty").click()
        self.assertEqual(QApplication.focusWidget().accessibleName(), "Turn off teencode in kitty")

    def test_removing_the_last_entry_keeps_focus_on_the_page(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]})
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        settle()
        self.button(page, "Turn off teencode in zalo").setFocus()
        self.button(page, "Turn off teencode in zalo").click()
        settle()
        # On a page of its own the title heads it; in a tab, the tab names it.
        self.assertIs(QApplication.focusWidget(), page.title)

    def test_tab_reaches_the_list_before_the_bottom_bar_after_a_remove(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        self.button(page, "Turn off teencode in zalo").click()
        settle()
        listed = set(page.lines.findChildren(QPushButton))
        widget = page.title
        for _step in range(500):
            widget = widget.nextInFocusChain()
            if widget in listed:
                break
            self.assertIsNot(widget, window.btn_reset)
        else:
            self.fail("no list button in the Tab order")

    def test_focus_stays_with_the_app_when_its_button_goes(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"].insert(0, {"App": "anki", "Vietnamese": "True"})
        fake.sub_configs["teencode_apps"].append({"App": "kitty"})
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        self.button(page, "Forget the language of kitty").setFocus()
        fake.values["ToggleScope"] = "All apps"
        window._refresh_statuses()
        self.assertEqual(QApplication.focusWidget().accessibleName(), "Turn off teencode in kitty")

    def test_focus_survives_a_redraw_while_another_window_is_active(self):
        fake = FakeDBusHandler(sub_configs=tables())
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        self.button(page, "Turn off teencode in zalo").setFocus()
        QApplication.setActiveWindow(None)
        fake.sub_configs["teencode_apps"].append({"App": "anki"})
        # Coming back to the window is what redraws the page.
        QApplication.setActiveWindow(window)
        settle()
        self.assertIn("anki", self.texts(page))
        self.assertEqual(QApplication.focusWidget().accessibleName(), "Turn off teencode in zalo")

    def test_a_focused_button_pushed_down_by_a_new_app_stays_in_view(self):
        def run_loop():
            # settle() alone neither lays out the rows nor runs timers.
            for _ in range(5):
                QApplication.processEvents()
            settle()

        apps = [{"App": f"app{n:02d}"} for n in range(1, 25)]
        fake = FakeDBusHandler(sub_configs={"teencode_apps": apps})
        window, page = self.window(fake)
        window.show()
        QApplication.setActiveWindow(window)
        run_loop()
        self.button(page, "Turn off teencode in app24").setFocus()
        run_loop()
        # Scrolled away with the wheel after tabbing to it.
        page.scroll.verticalScrollBar().setValue(0)
        run_loop()
        fake.sub_configs["teencode_apps"].insert(0, {"App": "aaa"})
        # Qt scrolls to the focus when it is set, before the new row is laid out above it.
        window.per_app_changed()
        run_loop()
        focused = QApplication.focusWidget()
        self.assertEqual(focused.accessibleName(), "Turn off teencode in app24")
        viewport = page.scroll.viewport()
        top = focused.mapTo(viewport, QPoint(0, 0)).y()
        self.assertGreaterEqual(top, 0)
        self.assertLessEqual(top + focused.height(), viewport.height())

    def test_a_failed_read_says_so(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"].append({"App": "writer", "Vietnamese": "True"})
        window, page = self.window(fake)
        button = self.button(page, "Forget the language of kitty")
        with mock.patch.object(fake, "get_config", return_value=None):
            button.click()
        self.assertEqual(window.message_bar.label.text(), per_app_page.read_failed_text())

    def test_the_name_follows_the_other_spelling(self):
        fake = FakeDBusHandler(sub_configs={"app_rules": [{"App": "writer.desktop", "Mode": "5"}]})
        window, page = self.window(fake)
        self.assertIsNotNone(self.button(page, "Remove own mode of writer.desktop"))
        fake.sub_configs["app_rules"].append({"App": "writer", "Mode": "5"})
        window._refresh_statuses()
        self.assertIsNotNone(self.button(page, "Remove own mode of writer"))

    def test_the_advanced_page_line_follows_a_change_made_here(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]})
        window, page = self.window(fake)
        advanced = window.show_page("advanced")
        self.assertEqual(advanced._teencode.text.text(), "On in zalo")
        window.show_page("per-app")
        self.button(page, "Turn off teencode in zalo").click()
        self.assertEqual(advanced._teencode.text.text(), "Not on in any app.")

    def test_a_gone_item_still_updates_defaults(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "zalo"}]})
        window, page = self.window(fake)
        window._check_all_pages()
        fake.sub_configs["teencode_apps"] = []
        self.button(page, "Turn off teencode in zalo").click()
        self.assertFalse(window.btn_reset.isEnabled())

    def test_an_app_name_is_not_read_as_markup(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "<b>x</b>"}]})
        _window, page = self.window(fake)
        settle()
        name = next(
            label for label in page.lines.findChildren(QLabel) if label.text() == "<b>x</b>"
        )
        # As markup it would draw one bold "x", far narrower than the stored name.
        self.assertGreaterEqual(
            name.sizeHint().width(), name.fontMetrics().horizontalAdvance("<b>x</b>")
        )

    def test_the_empty_text_follows_the_mode_menu_key(self):
        fake = FakeDBusHandler(values={"ModeMenuKey": {"0": "grave"}}, sub_configs={})
        window, page = self.window(fake)
        fake.values["ModeMenuKey"] = {"0": "Control+grave"}
        window._refresh_statuses()
        self.assertIn("Ctrl+`", self.texts(page)[0])


if __name__ == "__main__":
    unittest.main()
