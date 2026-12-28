# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The BiAn page of the Qt window: when it shows, and what its rows say and open."""

import unittest
from pathlib import Path
from unittest import mock

# isort: off
from support import FakeDBusHandler, app, shown
from core.brand import BIAN_ICON
from core.catalog import VALUE_HINTS, WEB_LINKS, SettingsCategory, bian_url
from qtpy.QtCore import QPoint
from qtpy.QtGui import QColor, QImageReader, QPalette
from qtpy.QtWidgets import QLabel, QPushButton
from ui import brand
from ui.main_window import NgoSenSettingsWindow

from core import page_status
from core.settings_model import SettingsModel

# isort: on

BIAN = {"InputMethod": "BiAn"}
ONE_APP = {"input_method_apps": [{"App": "kate", "Value": "BiAn"}]}


class BianPageTest(unittest.TestCase):
    def window(self, values=None, sub_configs=None):
        self.fake = FakeDBusHandler(values, sub_configs)
        window = NgoSenSettingsWindow(dbus_handler=self.fake)
        self.addCleanup(window.close)
        window.show()
        app.processEvents()
        return window

    def in_sidebar(self, window):
        row, _index = window._page_names["bian"]
        return not window.sidebar.item(row).isHidden()

    def titled(self, window):
        return window.sidebar.currentItem().text()

    def choose(self, window, method):
        combo = window.show_page("typing").control_for("InputMethod")
        combo.setCurrentIndex(combo.findData(method))

    def test_the_page_is_in_the_sidebar_only_while_bian_is_used(self):
        self.assertFalse(self.in_sidebar(self.window()))
        self.assertTrue(self.in_sidebar(self.window(BIAN)))
        self.assertTrue(self.in_sidebar(self.window(sub_configs=ONE_APP)))

    def test_it_comes_right_after_typing(self):
        window = self.window(BIAN)
        self.assertEqual(
            [window.sidebar.item(i).text() for i in range(2)], ["Typing", "BiAn typing"]
        )

    def test_choosing_bian_shows_the_page_and_leaving_it_hides_it(self):
        window = self.window()
        self.choose(window, "BiAn")
        window.save_pending()
        self.assertTrue(self.in_sidebar(window))
        self.choose(window, "Telex")
        window.save_pending()
        self.assertFalse(self.in_sidebar(window))

    def test_the_button_under_the_input_method_opens_the_page_before_the_save(self):
        window = self.window()
        button = next(
            b
            for b in window.show_page("typing").findChildren(QPushButton)
            if getattr(b, "page_name", None) == "bian"
        )
        self.assertFalse(shown(button))
        self.choose(window, "BiAn")
        self.assertTrue(shown(button))
        button.click()
        self.assertEqual(self.fake.values["InputMethod"], "BiAn")
        self.assertEqual(self.titled(window), "BiAn typing")

    def test_an_open_page_gives_way_when_bian_goes(self):
        window = self.window(BIAN)
        window.show_page("bian")
        self.fake.values["InputMethod"] = "Telex"
        window._refresh_statuses()
        self.assertEqual(self.titled(window), "Typing")

    @unittest.skipUnless(b"svg" in QImageReader.supportedImageFormats(), "no SVG image plugin")
    def test_the_icon_takes_the_text_colour_of_the_window(self):
        path = str(
            Path(__file__).parents[2] / f"data/icons/hicolor/scalable/actions/{BIAN_ICON}.svg"
        )
        palette = QPalette()
        palette.setColor(QPalette.Text, QColor("#ffffff"))
        with mock.patch.object(brand.QStandardPaths, "locate", return_value=path):
            image = brand.symbolic_icon(BIAN_ICON, palette).pixmap(16, 16).toImage()
        self.assertEqual(image.pixelColor(3, 11).name(), "#ffffff")
        self.assertEqual(image.pixelColor(0, 0).alpha(), 0)

    def test_the_page_stays_while_fcitx5_restarts(self):
        window = self.window(BIAN)
        window.show_page("bian")
        with mock.patch.object(self.fake, "get_config", return_value=None):
            window._refresh_statuses()
        self.assertTrue(self.in_sidebar(window))
        self.assertEqual(self.titled(window), "BiAn typing")

    def test_a_setting_found_while_hidden_leads_to_the_input_method(self):
        window = self.window()
        window.search_field.setText("BiAn level")
        box = window.search_results
        self.assertTrue(box.item(0).text().startswith("BiAn level"), box.item(0).text())
        window.open_search_result(box.item(0))
        self.assertEqual(self.titled(window), "Typing")
        self.assertIs(window.focusWidget(), window.show_page("typing").control_for("InputMethod"))

    def test_opening_a_setting_follows_the_same_rule(self):
        window = self.window()
        self.assertTrue(window.open_setting("BiAnLevel"))
        self.assertEqual(self.titled(window), "Typing")
        window = self.window(BIAN)
        self.assertTrue(window.open_setting("BiAnLevel"))
        self.assertEqual(self.titled(window), "BiAn typing")

    def test_each_level_explains_itself_and_is_saved(self):
        window = self.window(BIAN)
        page = window.show_page("bian")
        combo = page.control_for("BiAnLevel")
        self.assertEqual([combo.itemData(i) for i in range(combo.count())], ["1", "2", "3", "4"])
        for level, (hint, example) in VALUE_HINTS["BiAnLevel"].items():
            combo.setCurrentIndex(combo.findData(level))
            texts = [label.text() for label in page.findChildren(QLabel) if shown(label)]
            self.assertIn(hint, texts)
            self.assertIn(example, texts)
        window.save_pending()
        self.assertEqual(self.fake.values["BiAnLevel"], "4")

    def test_the_shorter_way_needs_the_box(self):
        page = self.window({**BIAN, "BiAnHints": "Off"}).show_page("bian")
        self.assertFalse(shown(page.control_for("BiAnHintShorter")))
        combo = page.control_for("BiAnHints")
        combo.setCurrentIndex(combo.findData("Always"))
        self.assertTrue(shown(page.control_for("BiAnHintShorter")))

    def test_the_links_open_the_site_at_the_lesson_of_the_level(self):
        page = self.window({**BIAN, "BiAnLevel": "3"}).show_page("bian")
        opened = []
        with mock.patch(
            "ui.pages.dynamic_settings.QDesktopServices.openUrl",
            side_effect=lambda url: opened.append(url.toString()),
        ):
            for links in WEB_LINKS.values():
                for label, _hint, _place in links:
                    next(b for b in page.findChildren(QPushButton) if b.text() == label).click()
        site = "https://ngosen.github.io/bian/#"
        places = ("bat-dau", "luyen-cau", "tra-ma", "bai-7")
        self.assertEqual(opened, [site + place for place in places])
        self.assertEqual(bian_url(None, "2"), site + "bai-5")

    def test_the_notes_name_the_lock_key_while_it_is_off(self):
        model = SettingsModel(FakeDBusHandler({**BIAN, "LockWordModifier": "Disabled"}))
        model.load()
        self.assertIn("Tap Ctrl to keep the word as typed", page_status.bian_notes(model))
        model.current["LockWordModifier"] = "Ctrl"
        self.assertNotIn("Tap Ctrl", page_status.bian_notes(model))

    def test_the_note_of_the_quick_page_is_above_the_macros(self):
        window = self.window(BIAN)
        page = window.show_page("quick")
        (note,) = page.findChildren(QLabel, "BianNote")
        self.assertTrue(shown(note))
        self.assertLess(note.mapTo(page, QPoint()).y(), page.table.mapTo(page, QPoint()).y())

    def test_other_pages_say_what_bian_does_not_use(self):
        window = self.window(BIAN)
        for name in ("typing", "quick", "advanced"):
            page = window.show_page(name)
            pages = [p for p in window._pages if p is page or page.isAncestorOf(p)]
            notes = [n for p in pages for n in p.findChildren(QLabel, "BianNote") if shown(n)]
            self.assertTrue(notes and notes[0].text().startswith("Not in use with BiAn"), name)
        self.choose(window, "Telex")
        window.save_pending()
        self.assertEqual(
            [n.text() for n in window.findChildren(QLabel, "BianNote") if n.text()],
            [page_status.bian_notes(None)] * ("bian" in self._built(window)),
        )

    def _built(self, window):
        built = [p for p in window._pages if getattr(p, "category", None) == SettingsCategory.BIAN]
        return ["bian"] if built else []


if __name__ == "__main__":
    unittest.main()
