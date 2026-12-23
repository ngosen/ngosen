# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import tempfile
import unittest
from unittest import mock

from core.catalog import SETTINGS_MAP
from core.settings_report import EDITOR_KEYS
from qtpy.QtCore import QEvent
from qtpy.QtWidgets import QApplication, QLabel, QPushButton
from support import FakeDBusHandler, app  # noqa: F401
from ui.main_window import NgoSenSettingsWindow
from ui.pages.about import AboutPage
from ui.pages.dynamic_settings import TipLine
from ui.pages.keymap_editor import KeymapEditorPage
from ui.pages.per_app import PerAppPage


class LayoutTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = tmp.name
        patcher = mock.patch.dict(os.environ, {"XDG_DATA_HOME": tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_sidebar_pages(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        items = [window.sidebar.item(r) for r in range(window.sidebar.count())]
        titles = [item.text() for item in items if not item.isHidden()]
        self.assertEqual(
            titles,
            [
                "Typing",
                "Quick typing",
                "Advanced",
                "Convert",
                "What's new & tips",
                "Check my machine",
                "About",
            ],
        )

    def test_about_description_takes_the_page_width(self):
        page = AboutPage()
        page.resize(700, 700)
        page.show()
        app.processEvents()
        self.addCleanup(page.close)
        desc = page.findChild(QLabel, "AboutDescription")
        # The page margins are 40px a side; a squeezed label gets only its text hint width.
        self.assertGreater(desc.width(), page.width() - 120)

    def test_backup_buttons_sit_in_the_bottom_bar(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        texts = {b.text().replace("&", "") for b in window.findChildren(QPushButton)}
        self.assertTrue({"Restore defaults…", "Back Up…", "Restore…"} <= texts)

    def test_the_bottom_bar_shows_only_on_settings_pages(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        window.show()
        for name, shown in (
            ("typing", True),
            ("macros", True),
            ("whats-new", False),
            ("check", False),
            ("about", False),
        ):
            window.show_page(name)
            self.assertEqual(window.bottom_bar.isVisible(), shown, name)

    def test_opening_straight_on_a_page_hides_the_bottom_bar(self):
        for name in ("check", "whats-new"):
            window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
            self.addCleanup(window.close)
            window.show_page(name)
            window.show()
            app.processEvents()
            self.assertFalse(window.bottom_bar.isVisible(), name)

    def test_a_message_follows_the_page_bottom_when_the_bar_comes_back(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        window.resize(750, 500)
        window.show()
        window.show_page("check")
        app.processEvents()
        window._show_message("Saved.", keep=True)
        app.processEvents()
        window.show_page("typing")
        app.processEvents()
        message = window.message_bar.geometry()
        self.assertLessEqual(message.bottom(), window.content_stack.geometry().bottom())
        self.assertLess(window.content_stack.geometry().bottom() - message.bottom(), 20)
        self.assertFalse(message.intersects(window.bottom_bar.geometry()))

    def test_the_backup_tip_does_not_depend_on_the_page_it_shows_on(self):
        po = os.path.join(os.path.dirname(__file__), "..", "..", "po", "vi.po")
        with open(po, encoding="utf-8") as f:
            text = f.read()
        self.assertIn('msgstr "“Sao lưu…” và “Khôi phục…” ở đáy các trang cài đặt', text)
        self.assertIn('msgid "Restore &defaults…"\nmsgstr "Đưa về &mặc định…"', text)
        self.assertNotIn("and “Restore…” below", text)

    def test_change_on_a_second_tab_is_saved(self):
        fake = FakeDBusHandler({"EnableCustomKeymap": "False"})
        window = NgoSenSettingsWindow(dbus_handler=fake)
        window.sidebar.setCurrentRow(
            next(
                r
                for r in range(window.sidebar.count())
                if window.sidebar.item(r).text() == "Dictionary & keymap"
            )
        )
        keymap = window.findChild(KeymapEditorPage)
        keymap.cb_enable.click()
        window.save_pending()
        self.assertEqual(fake.values["EnableCustomKeymap"], "True")

    def test_restore_can_be_undone(self):
        fake = FakeDBusHandler(
            {"AutoNonVnRestore": "True"}, {"ngosen-macro": [{"Key": "kg", "Value": "khô gà"}]}
        )
        window = NgoSenSettingsWindow(dbus_handler=fake)
        path = os.path.join(self.tmp, "backup.json")
        window.export_backup(path)
        with open(path, encoding="utf-8") as f:
            self.assertEqual(json.load(f)["macros"], [{"Key": "kg", "Value": "khô gà"}])

        fake.values["AutoNonVnRestore"] = "False"
        fake.sub_configs["ngosen-macro"] = []
        window.reload_pages()
        window.restore_backup(path)
        self.assertEqual(fake.values["AutoNonVnRestore"], "True")
        self.assertEqual(fake.sub_configs["ngosen-macro"], [{"Key": "kg", "Value": "khô gà"}])
        self.assertIn("ngosen", fake.reloads)

        window.btn_undo.click()
        self.assertEqual(fake.values["AutoNonVnRestore"], "False")
        self.assertEqual(fake.sub_configs["ngosen-macro"], [])


if __name__ == "__main__":
    unittest.main()


class SubpageTest(unittest.TestCase):
    def setUp(self):
        self.window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.advanced = self.window.show_page("advanced")

    def link(self, name):
        return next(
            b
            for b in self.advanced.findChildren(QPushButton)
            if getattr(b, "page_name", None) == name
        )

    def test_a_row_of_advanced_opens_its_page_and_back_returns(self):
        self.link("per-app").click()
        self.assertIsInstance(self.window.content_stack.currentWidget(), PerAppPage)
        self.assertFalse(self.window.back_button.isHidden())
        self.assertEqual(self.window.back_button.text(), "Advanced")
        self.window.back_button.click()
        self.assertIs(self.window.content_stack.currentWidget(), self.advanced)
        self.assertTrue(self.window.back_button.isHidden())

    def test_the_dictionary_and_keymap_open_on_their_tab(self):
        for name, tab in (("keymap", "Keymap"), ("dictionary", "Dictionary")):
            self.link(name).click()
            tabs = self.window.content_stack.currentWidget()
            self.assertEqual(tabs.tabText(tabs.currentIndex()), tab)
            self.assertFalse(self.window.back_button.isHidden())


class PlacementTest(unittest.TestCase):
    # Lists the window opens by a button, and a key the fixture still carries.
    NOT_SETTINGS = {"AppRules", "MacroEditor", "CustomKeymap", "useSurroundingTextIfPossible"}

    def test_every_setting_is_on_exactly_one_page(self):
        path = os.path.join(os.path.dirname(__file__), "config-metadata.json")
        with open(path, encoding="utf-8") as f:
            keys = [item[0] for group in json.load(f) for item in group[1]]
        for key in keys:
            pages = [
                c.name for c, groups in SETTINGS_MAP.items() for k in groups.values() if key in k
            ]
            pages += [name for name, editor in EDITOR_KEYS.items() if key in editor]
            with self.subTest(key=key):
                self.assertEqual(len(pages), 0 if key in self.NOT_SETTINGS else 1, pages)


class RunningLineTest(unittest.TestCase):
    def test_the_typing_page_says_ngosen_runs_and_links_to_the_check(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler({"InputMethod": "VNI"}))
        self.addCleanup(window.close)
        typing = window.show_page("typing")
        line = typing.findChild(QLabel, "RunningLine")
        self.assertEqual(line.text(), "Ngó Sen is running, typing VNI.")
        typing.findChild(QLabel, "CheckLink").linkActivated.emit("check")
        self.assertEqual(window.sidebar.currentItem().text(), "Check my machine")

    def typing_page(self, fake):
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        return window.show_page("typing")

    def running_lines(self, page):
        QApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        return [line.text() for line in page.findChildren(QLabel, "RunningLine")]

    def test_a_reload_leaves_one_line(self):
        page = self.typing_page(FakeDBusHandler())
        page.load_config()
        self.assertEqual(self.running_lines(page), ["Ngó Sen is running, typing Telex."])

    def test_the_line_follows_the_input_method_once_saved(self):
        page = self.typing_page(FakeDBusHandler())
        page.update_config("InputMethod", "VNI")
        page.refresh_status()
        self.assertEqual(self.running_lines(page), ["Ngó Sen is running, typing Telex."])
        page.save_data()
        page.refresh_status()
        self.assertEqual(self.running_lines(page), ["Ngó Sen is running, typing VNI."])

    def offered(self, page):
        combo = page.control_for("InputMethod")
        return [combo.itemData(i) for i in range(combo.count())]

    def test_a_retired_input_method_shows_only_to_who_uses_it(self):
        offered = ["Telex", "VNI", "Telex + VNI", "Custom"]
        self.assertEqual(self.offered(self.typing_page(FakeDBusHandler())), offered)
        fake = FakeDBusHandler({"InputMethod": "VIQR"})
        page = self.typing_page(fake)
        self.assertEqual(page.control_for("InputMethod").currentData(), "VIQR")
        self.assertEqual(len(self.offered(page)), len(offered) + 1)
        self.assertEqual(fake.values["InputMethod"], "VIQR")

    def test_a_retired_input_method_set_elsewhere_is_shown(self):
        fake = FakeDBusHandler()
        page = self.typing_page(fake)
        page.window().show()
        combo = page.control_for("InputMethod")
        width = combo.sizeHint().width()
        fake.values["InputMethod"] = "VNI Bàn phím tiếng Pháp"
        page.refresh_status()
        self.assertEqual(combo.currentData(), "VNI Bàn phím tiếng Pháp")
        self.assertGreater(combo.sizeHint().width(), width)
        self.assertEqual(fake.values["InputMethod"], "VNI Bàn phím tiếng Pháp")

    def test_a_reload_leaves_one_tip(self):
        page = self.typing_page(FakeDBusHandler())
        page.load_config()
        QApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        self.assertEqual(len(page.findChildren(TipLine)), 1)

    def test_the_line_says_so_when_fcitx5_does_not_answer(self):
        fake = FakeDBusHandler()
        page = self.typing_page(fake)
        # Only here: the window's later checks would otherwise meet an fcitx5 that never answers.
        with mock.patch.object(fake, "get_config", return_value=None):
            page.refresh_status()
            self.assertEqual(self.running_lines(page), ["Ngó Sen is not running."])

    def test_the_line_says_so_when_the_group_lacks_ngosen(self):
        fake = FakeDBusHandler()
        fake.group = ("Default", "us", [("keyboard-us", "")])
        page = self.typing_page(fake)
        self.assertIn("not in the fcitx5 input method list", self.running_lines(page)[0])
        # A group that cannot be read says nothing against it.
        with mock.patch.object(fake, "input_method_names", return_value=None):
            page.refresh_status()
        self.assertEqual(self.running_lines(page), ["Ngó Sen is running, typing Telex."])

    def test_a_long_input_method_name_needs_no_sideways_scrolling(self):
        page = self.typing_page(FakeDBusHandler({"InputMethod": "Telex + VNI + VIQR"}))
        page.window().resize(750, 600)
        page.window().show()
        page.resize(500, 600)
        app.processEvents()
        self.assertFalse(page.scroll.horizontalScrollBar().isVisible())
