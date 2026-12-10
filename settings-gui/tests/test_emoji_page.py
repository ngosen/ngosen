# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest
from unittest import mock

# isort: off
from support import FakeDBusHandler, app
from qtpy.QtCore import QCoreApplication, QEvent
from qtpy.QtWidgets import QLabel
from ui.components import KeyCap
from ui.main_window import NgoSenSettingsWindow
from ui.pages.emoji_page import EmojiPage

from core.emoji_table import EMOJI, GROUPS

# isort: on

SETTINGS = (
    "EmojiSuggestions",
    "EmojiOfferAt",
    "EmojiPickKeys",
    "EmojiShown",
    "EmojiPlacement",
    "EmojiBuiltinWords",
    "YahooEmoticons",
    "EnglishEmojiKeywords",
)


class EmojiPageTest(unittest.TestCase):
    # Most tests open the page as a user who had the built-in keywords before they could be turned off.
    def open(self, fake=None, builtin=True):
        self.fake = fake or FakeDBusHandler()
        if builtin:
            self.fake.values["EmojiBuiltinWords"] = "True"
        self.window = NgoSenSettingsWindow(dbus_handler=self.fake)
        self.addCleanup(self.window.close)
        self.window.resize(1000, 800)
        self.window.show()
        self.page = self.window.show_page("emoji")
        app.processEvents()
        return self.page

    def test_a_reload_after_a_failed_one_shows_the_new_example(self):
        values = {"EmojiSuggestions": "False", "EnglishEmojiKeywords": "False"}
        page = self.open(FakeDBusHandler(values))
        with mock.patch.object(self.fake, "get_config", return_value=None):
            page.load_config()
        QCoreApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        self.fake.values.update(EmojiSuggestions="True", EnglishEmojiKeywords="True")
        page.load_config()
        app.processEvents()
        self.assertTrue(page._example.isVisibleTo(page))

    def test_words_that_could_not_be_read_say_so(self):
        page = self.open(FakeDBusHandler(failing_tables={"emoji_words"}))
        line = page.findChild(QLabel, "ReadFailedLine")
        self.assertTrue(line.isVisibleTo(page))
        page = self.open()
        self.assertFalse(page.findChild(QLabel, "ReadFailedLine").isVisibleTo(page))

    def test_words_are_read_again_once_fcitx5_answers(self):
        words = {"emoji_words": [{"Emoji": "😂", "Keyword": "haha", "On": "True"}]}
        page = self.open(FakeDBusHandler(sub_configs=words, failing_tables={"emoji_words"}))
        self.fake.failing_tables.clear()
        self.window._refresh_statuses()
        QCoreApplication.sendPostedEvents(None, QEvent.DeferredDelete)
        app.processEvents()
        self.assertEqual(page.words.edits, {("😂", "haha"): True})
        self.assertFalse(page.findChild(QLabel, "ReadFailedLine").isVisibleTo(page))

    def test_words_that_could_not_be_read_are_not_exported(self):
        page = self.open(FakeDBusHandler(failing_tables={"emoji_words"}))
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "shared.json")
        with open(path, "w") as f:
            f.write("kept")
        page.export_to(path)
        with open(path) as f:
            self.assertEqual(f.read(), "kept")

    def find(self, query):
        self.page.search.setText(query)
        self.page.search.returnPressed.emit()
        view = self.page.view
        # The page's layouts take a few passes to shrink to the filtered rows.
        for _ in range(20):
            app.processEvents()
            if view.height() == view.sizeHint().height():
                break
        self.page.scroll.ensureWidgetVisible(view)
        app.processEvents()
        self.page.view.fill()

    def row(self, emoji):
        self.find(emoji)
        return next(r for r in self.page.view.live.values() if r.emoji == emoji)

    @staticmethod
    def chip(row, word):
        return next(c for c in row.chips if c.text() == word)

    def saved_words(self):
        self.window.save_pending()
        return self.fake.sub_configs.get("emoji_words")

    def test_a_new_install_starts_with_every_word_off(self):
        self.open(builtin=False)
        row = self.row("😂")
        self.assertFalse(self.chip(row, "cười").isChecked())
        self.assertEqual(row.all_button.text(), "Turn all on")
        self.chip(row, "cười").click()
        self.assertEqual(self.saved_words(), [{"Keyword": "cười", "Emoji": "😂", "On": "True"}])

    def test_turn_all_sets_every_word_of_the_emoji(self):
        self.open(builtin=False)
        row = self.row("😂")
        row.all_button.click()
        self.assertTrue(self.chip(row, "cười").isChecked())
        self.assertTrue(self.chip(row, "haha").isChecked())
        self.assertEqual(row.all_button.text(), "Turn all off")
        row.all_button.click()
        self.assertFalse(any(c.isChecked() for c in row.chips))
        self.assertFalse(self.saved_words())

    def test_the_example_shows_the_keys_picked(self):
        page = self.open(FakeDBusHandler({"EmojiOfferAt": "After each word"}))
        self.assertTrue(page._steps[(False, False)].isVisibleTo(page))
        page = self.open(
            FakeDBusHandler(
                {
                    "EmojiOfferAt": "After each word",
                    "EmojiPickKeys": "Tab numbers them, then a digit",
                }
            )
        )
        self.assertTrue(page._steps[(False, True)].isVisibleTo(page))
        self.assertFalse(page._steps[(False, False)].isVisibleTo(page))

    def test_the_example_teaches_the_keys_chosen(self):
        for value, offer, key in (
            ("; the first, Tab the second", "; 😂  Tab 🤣  1. 😄", "Tab"),
            ("Tab the first, ; the second", "Tab 😂  ; 🤣  1. 😄", ";"),
            ("; the first", "; 😂  1. 🤣  2. 😄", "1"),
        ):
            page = self.open(FakeDBusHandler({"EmojiPickKeys": value}))
            self.assertEqual(page._offer_pills[0].text(), offer, value)
            self.assertEqual(page._pick_keys[0].findChild(KeyCap).text(), key, value)

    def test_the_page_opens_by_name_after_macros(self):
        self.assertIsInstance(self.open(), EmojiPage)
        titles = [self.window.sidebar.item(r).text() for r in range(self.window.sidebar.count())]
        self.assertEqual(titles.index("Emoji"), titles.index("Macros & Dictionary") + 1)

    def test_the_example_shows_the_steps_of_the_offer_timing(self):
        for value, sentence in (("At the end of a sentence", True), ("After each word", False)):
            page = self.open(FakeDBusHandler({"EmojiOfferAt": value}))
            self.assertEqual(page._steps[(True, False)].isVisible(), sentence, value)
            self.assertEqual(page._steps[(False, False)].isVisible(), not sentence, value)

    def test_clicking_a_word_saves_it_off(self):
        self.open()
        chip = self.chip(self.row("😂"), "cười")
        self.assertEqual(chip.accessibleName(), "Turn off cười for 😂")
        chip.click()
        self.assertEqual(chip.accessibleName(), "Turn on cười for 😂")
        self.assertEqual(self.saved_words(), [{"Keyword": "cười", "Emoji": "😂", "On": "False"}])
        self.assertEqual(self.window.message_label.text(), "Saved “😂”.")

    def test_a_word_typed_in_the_box_is_added_on(self):
        self.open()
        row = self.row("😂")
        self.assertIsNone(row.entry)
        row.new.click()
        self.assertTrue(row.add_button.isHidden())
        row.entry.setText("Hài Quá")
        self.assertFalse(row.add_button.isHidden())
        row.entry.returnPressed.emit()
        self.assertTrue(self.chip(row, "hài quá").isChecked())
        self.assertEqual(row.entry.text(), "")
        self.assertEqual(self.saved_words(), [{"Keyword": "hài quá", "Emoji": "😂", "On": "True"}])

    def test_the_row_grows_when_add_wraps_onto_a_new_line(self):
        self.open()
        for pause in (False, True):
            with self.subTest(pause=pause):
                row = self.row("😆")
                row.new.click()
                if pause:
                    app.processEvents()
                row.entry.setText("hí hí")
                app.processEvents()
                bottom = row.word_box.y() + row.add_button.geometry().bottom()
                self.assertLess(bottom, row.height())
                row.entry.clear()
                row.close_entry()

    def test_one_box_is_open_and_a_draft_stays_on_its_button(self):
        self.open()
        self.find("cười")
        first, second = list(self.page.view.live.values())[:2]
        first.new.click()
        first.entry.setText("vui ghê")
        second.new.click()
        self.assertIsNone(first.entry)
        self.assertEqual(first.new.text(), "vui ghê")
        self.assertIsNotNone(second.entry)
        first.new.click()
        self.assertEqual(first.entry.text(), "vui ghê")

    def test_an_empty_box_turns_back_into_the_button(self):
        self.open()
        row = self.row("😂")
        self.window.activateWindow()
        row.new.click()
        app.processEvents()
        self.assertTrue(row.entry.hasFocus())
        self.page.search.setFocus()
        app.processEvents()
        app.processEvents()
        self.assertIsNone(row.entry)
        self.assertFalse(row.new.isHidden())

    def test_as_before_puts_back_the_default_words(self):
        self.open()
        row = self.row("😂")
        self.assertTrue(row.reset_button.isHidden())
        self.chip(row, "cười").click()
        self.assertFalse(row.reset_button.isHidden())
        self.saved_words()
        row.reset_button.click()
        self.assertTrue(self.chip(row, "cười").isChecked())
        self.assertTrue(row.reset_button.isHidden())
        self.assertEqual(self.saved_words(), [])

    def test_a_failed_save_shows_the_word_as_it_was(self):
        self.open()
        chip = self.chip(self.row("😂"), "cười")
        with mock.patch.object(self.fake, "set_sub_config_list", return_value=False):
            chip.click()
            self.window.save_pending()
        chip = self.chip(self.row("😂"), "cười")
        self.assertTrue(chip.isChecked())
        self.assertFalse(self.page.is_modified())

    def test_the_line_names_the_apps_and_shows_them_on_the_per_app_page(self):
        self.open(FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "firefox"}]}))
        self.assertEqual(self.page._apps.text.text(), "On in firefox")
        per_app = self.window.show_page("per-app")
        self.window.show_page("emoji")
        self.page._apps.view.click()
        self.assertIs(self.window.content_stack.currentWidget(), per_app)

    def test_export_then_import_on_another_machine(self):
        page = self.open()
        page.words.add("👔", "sếp lớn")
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "words.json")
            page.export_to(path)
            self.open()
            self.page.import_from(path)
        self.assertEqual(self.saved_words(), [{"Keyword": "sếp lớn", "Emoji": "👔", "On": "True"}])

    def test_the_filters_change_the_count(self):
        self.open()
        count = self.page.count_line
        self.assertEqual(count.text(), f"{len(EMOJI)} emoji")
        flags = next(b for b in self.page.group_buttons.buttons() if b.text() == "Flags")
        flags.click()
        in_flags = sum(1 for row in EMOJI if GROUPS[row[1]] == "Flags")
        self.assertEqual(count.text(), f"{in_flags} emoji")
        self.page.group_buttons.buttons()[0].click()
        self.page.only_on.click()
        with_words = int(count.text().split()[0])
        self.assertLess(with_words, len(EMOJI))
        self.find("cười")
        self.assertLess(int(count.text().split()[0]), with_words)
        self.find("no such word")
        self.assertEqual(count.text(), "No emoji match")

    def test_only_rows_near_the_view_are_built(self):
        self.open()
        self.find("")
        self.assertTrue(self.page.view.live)
        self.assertLess(len(self.page.view.live), 100)
        bar = self.page.scroll.verticalScrollBar()
        bar.setValue(bar.maximum())
        app.processEvents()
        self.assertIn(len(self.page._shown) - 1, self.page.view.live)
        self.assertLess(len(self.page.view.live), 100)

    def test_the_settings_open_from_the_window(self):
        self.open()
        for key in SETTINGS:
            self.assertTrue(self.window.open_setting(key), key)
            self.assertIs(self.window.focusWidget(), self.page.control_for(key), key)

    def test_defaults_bring_back_words_and_apps(self):
        self.open(FakeDBusHandler(sub_configs={"emoji_apps": [{"App": "firefox"}]}))
        self.chip(self.row("😂"), "cười").click()
        self.window.save_pending()
        self.assertTrue(self.page.is_modified_from_default())
        with mock.patch("ui.main_window.confirm", return_value=True):
            self.window.on_restore_defaults()
        self.window.save_pending()
        self.assertEqual(self.fake.sub_configs["emoji_words"], [])
        self.assertEqual(self.fake.sub_configs["emoji_apps"], [])

    def test_defaults_turn_on_an_app_turned_off_after_opening(self):
        self.open()
        self.fake.sub_configs["emoji_apps"] = [{"App": "kate"}]
        with mock.patch("ui.main_window.confirm", return_value=True):
            self.window.on_restore_defaults()
        self.window.save_pending()
        self.assertEqual(self.fake.sub_configs["emoji_apps"], [])

    def test_the_hint_names_keys_saved_on_another_page(self):
        self.open()
        self.assertIn("press ` then w", self.page._apps.hint.text())
        self.fake.values.update(ModeMenuKey={"0": "Control+e"}, ShortcutEmoji="x")
        self.window.show_page("typing")
        self.window.show_page("emoji")
        app.processEvents()
        self.assertIn("press Ctrl+E then x", self.page._apps.hint.text())


if __name__ == "__main__":
    unittest.main()
