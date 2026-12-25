# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import re
import unittest
from unittest import mock

from chat_sample import ChatEngine
from core.chat_shorthand import ChatShorthand, Entry
from core.ngosen_call import NO_REPLY, NOT_RUNNING, TOO_OLD
from qtpy.QtCore import Qt
from qtpy.QtTest import QTest
from qtpy.QtWidgets import QLabel
from support import FakeDBusHandler, app, shown  # noqa: F401
from ui.main_window import NgoSenSettingsWindow
from ui.pages.macro_editor import EXPAND, KEY, SOURCE, VALUE, MacroEditorPage

from core import chat_shorthand

NOT_RUNNING_LINE = "Ngó Sen is not running. Type something with it, then try again."


class ListingTest(unittest.TestCase):
    def test_entries_come_by_key(self):
        listing = "ko\tkhông\tkept\nae\tanh em\t\ndc\tđược\tkept\nbgio\tbây giờ"
        self.assertEqual(
            chat_shorthand.parse(listing),
            [
                Entry("ae", "anh em", False),
                Entry("bgio", "bây giờ", False),
                Entry("dc", "được", True),
                Entry("ko", "không", True),
            ],
        )

    def test_lines_that_are_no_entry_are_left_out(self):
        self.assertEqual(chat_shorthand.parse(""), [])
        self.assertEqual(
            chat_shorthand.parse("ko\n\tkhông\t\n\nae\tanh em\t"), [Entry("ae", "anh em", False)]
        )

    def test_the_filters_and_search(self):
        shows = chat_shorthand.shows
        self.assertTrue(shows("all", True, False, "", "ko", "không"))
        self.assertTrue(shows("mine", False, False, "", "kg", "khô gà"))
        self.assertFalse(shows("mine", True, False, "", "ko", "không"))
        self.assertFalse(shows("builtin", False, False, "", "kg", "khô gà"))
        self.assertTrue(shows("off", True, True, "", "ko", "không"))
        self.assertFalse(shows("off", True, False, "", "ae", "anh em"))
        self.assertFalse(shows("off", False, False, "", "kg", "khô gà"))
        self.assertTrue(shows("all", True, False, "KHÔ", "ko", "không"))
        self.assertFalse(shows("all", True, False, "xyz", "ko", "không"))

    def test_the_count_line(self):
        entries = chat_shorthand.parse("ko\tkhông\tkept\nae\tanh em\t")
        self.assertEqual(
            chat_shorthand.count_line(3, entries), "3 yours · 2 built-in, 1 turned off"
        )
        self.assertEqual(chat_shorthand.count_line(0, entries[:1]), "0 yours · 1 built-in")
        self.assertEqual(chat_shorthand.count_line(2, None), "2 yours")


class CallsTest(unittest.TestCase):
    def test_the_entries_come_from_the_running_ngosen(self):
        entries, why = ChatShorthand(ChatEngine(kept=["ko"])).entries()
        self.assertIsNone(why)
        self.assertEqual(
            [(e.key, e.kept) for e in entries], [("ae", False), ("dc", False), ("ko", True)]
        )

    def test_a_ngosen_that_cannot_be_asked_says_why(self):
        fake = FakeDBusHandler()
        for answer, line in (
            (NOT_RUNNING[0], NOT_RUNNING_LINE),
            (
                TOO_OLD,
                "The running Ngó Sen is older than this window. Restart fcitx5, then try again.",
            ),
            (NO_REPLY, "Ngó Sen did not answer. Try again."),
            (None, "No desktop session bus, so Ngó Sen cannot be reached."),
            ("org.example.Other", "Could not read the abbreviations: org.example.Other"),
        ):
            fake.ngosen_answers = {"ChatShorthandList": answer}
            self.assertEqual(ChatShorthand(fake).entries(), (None, line), answer)
        # Until it is used, fcitx5 has not loaded Ngó Sen.
        self.assertEqual(ChatShorthand(FakeDBusHandler()).entries(), (None, NOT_RUNNING_LINE))

    def test_turning_one_off_and_on_asks_the_matching_method(self):
        fake = ChatEngine(kept=["dc"])
        chat = ChatShorthand(fake)
        self.assertEqual(chat.set_expands("ko", False), (True, "Saved “ko”: kept as typed."))
        self.assertEqual(chat.set_expands("dc", True), (True, "Saved “dc”: expands."))
        self.assertEqual(
            fake.asked, [("KeepShorthandAsTyped", "ko"), ("ExpandShorthandAgain", "dc")]
        )
        self.assertEqual(fake.kept, {"ko"})

    def test_a_change_that_failed_says_why(self):
        fake = ChatEngine(refuses="Permission denied")
        self.assertEqual(
            ChatShorthand(fake).set_expands("ko", False),
            (False, "Could not change “ko”: Permission denied"),
        )
        self.assertEqual(
            ChatShorthand(FakeDBusHandler()).set_expands("ko", True), (False, NOT_RUNNING_LINE)
        )
        older = FakeDBusHandler()
        older.ngosen_answers = {"KeepShorthandAsTyped": TOO_OLD}
        self.assertIn("older than this window", ChatShorthand(older).set_expands("ko", False)[1])


def engine_with_macros(kept=(), macros=(), refuses="", holds=False):
    fake = ChatEngine(kept=kept, refuses=refuses, holds=holds)
    fake.sub_configs["ngosen-macro"] = [{"Key": k, "Value": v} for k, v in macros]
    return fake


class QtPageTest(unittest.TestCase):
    def page(self, fake):
        page = MacroEditorPage(fake)
        self.messages = []
        page._page_message = lambda text, error=False, undo=None: self.messages.append(
            (text, error, undo)
        )
        return page

    def test_the_offer_turns_on_only_the_ticked_ones(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        self.assertFalse(page._hinted["ChatShorthand"].isVisibleTo(page))
        self.assertTrue(page.chat_offer.isVisibleTo(page))
        self.assertIs(page.control_for("ChatShorthand"), page.chat_offer_button)
        page.chat_offer_button.click()
        self.assertEqual(
            [box.text() for box in page.chat_boxes], ["ae → anh em", "dc → được", "ko → không"]
        )
        self.assertEqual(page.chat_preview_title.text(), "3 abbreviations often typed in chat")
        next(box for box in page.chat_boxes if box.property("key") == "ko").click()
        self.assertEqual(page.chat_turn_on.text(), "Turn on 2")
        page.chat_turn_on.click()
        self.assertEqual(fake.kept, {"ko"})
        self.assertTrue(page._shown_options()["ChatShorthand"])
        self.assertTrue(page._hinted["ChatShorthand"].isVisibleTo(page))
        self.assertFalse(page.chat_offer.isVisibleTo(page))

    def test_unticking_all_leaves_nothing_to_turn_on(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        for box in page.chat_boxes:
            box.click()
        self.assertFalse(page.chat_turn_on.isEnabled())

    def test_chat_stays_off_when_an_unticked_one_cannot_be_kept(self):
        fake = ChatEngine(refuses="Permission denied")
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        page.chat_boxes[0].click()
        page.chat_turn_on.click()
        self.assertFalse(page._shown_options()["ChatShorthand"])
        self.assertEqual(self.messages[-1][:2], ("Could not turn off the ones you unticked.", True))

    def test_a_change_made_while_the_preview_is_open_stays(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        fake.kept.add("dc")
        next(box for box in page.chat_boxes if box.property("key") == "ko").click()
        page.chat_turn_on.click()
        self.assertEqual(fake.kept, {"dc", "ko"})

    def test_a_list_that_comes_late_is_shown_before_anything_turns_on(self):
        fake = ChatEngine(missing={"ChatShorthandList"})
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        self.assertEqual(page.chat_boxes, [])
        fake.missing.clear()
        page.chat_turn_on.click()
        self.assertFalse(page._shown_options()["ChatShorthand"])
        self.assertEqual(len(page.chat_boxes), 3)
        page.chat_offer_button.click()
        self.assertEqual(len(self.rows(page)), 3)

    def test_a_list_lost_after_the_preview_opened_turns_nothing_on(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        page.chat_boxes[0].click()
        fake.missing.add("ChatShorthandList")
        page.chat_turn_on.click()
        self.assertFalse(page._shown_options()["ChatShorthand"])
        self.assertEqual(fake.values["ChatShorthand"], "False")

    def test_a_failed_save_leaves_the_unticked_words_kept(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        next(box for box in page.chat_boxes if box.property("key") == "ko").click()
        with mock.patch.object(page.macros, "save", return_value=False):
            page.chat_turn_on.click()
        self.assertEqual(fake.kept, {"ko"})

    def test_turning_on_again_before_the_save_still_keeps_the_unticked(self):
        fake = ChatEngine()
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        page = window.show_page("quick")
        page.cb_chat.setChecked(False)
        page.chat_offer_button.click()
        next(box for box in page.chat_boxes if box.property("key") == "ko").click()
        page.chat_turn_on.click()
        self.assertEqual((fake.kept, fake.values["ChatShorthand"]), ({"ko"}, "True"))

    def test_a_word_changed_in_the_list_shows_in_the_preview(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        page = self.page(fake)
        page.chat_offer_button.click()
        page._set_expands("dc", False)
        self.assertFalse(next(b for b in page.chat_boxes if b.property("key") == "dc").isChecked())
        self.assertEqual(page.chat_turn_on.text(), "Turn on 2")

    def test_the_preview_says_they_expand_in_terminals_when_chosen_before(self):
        fake = ChatEngine()
        fake.values.update({"ChatShorthand": "False", "ChatShorthandInTerminals": "True"})
        page = self.page(fake)
        page.chat_offer_button.click()
        self.assertIn("in terminals they can", page.chat_preview_text.text())

    def test_undo_takes_back_the_switch_and_the_unticked_words(self):
        fake = ChatEngine()
        fake.values["ChatShorthand"] = "False"
        window = NgoSenSettingsWindow(dbus_handler=fake)
        self.addCleanup(window.close)
        page = window.show_page("quick")
        page.chat_offer_button.click()
        next(box for box in page.chat_boxes if box.property("key") == "ko").click()
        page.chat_turn_on.click()
        self.assertEqual((fake.kept, fake.values["ChatShorthand"]), ({"ko"}, "True"))
        window.undo()
        self.assertEqual((fake.kept, fake.values["ChatShorthand"]), (set(), "False"))

    def rows(self, page):
        table = page.table
        return [
            (
                table.item(row, KEY).text(),
                table.item(row, VALUE).text(),
                table.item(row, SOURCE).text(),
                bool(page._builtin(row)) and table.item(row, EXPAND).checkState() == Qt.Checked,
            )
            for row in range(table.rowCount())
        ]

    def shown_keys(self, page):
        table = page.table
        return [
            table.item(row, KEY).text()
            for row in range(table.rowCount())
            if not table.isRowHidden(row)
        ]

    def row_of(self, page, key, builtin=True):
        return next(
            row
            for row in range(page.table.rowCount())
            if page.table.item(row, KEY).text() == key and bool(page._builtin(row)) == builtin
        )

    def muted(self, page, row):
        return page.table.item(row, KEY).data(Qt.ForegroundRole) is not None

    def test_the_switch_is_saved_and_read_back(self):
        fake = FakeDBusHandler()
        page = MacroEditorPage(fake)
        self.assertFalse(page.cb_chat.isChecked())
        self.assertFalse(page.is_modified())
        self.assertFalse(page.is_modified_from_default())
        page.cb_chat.setChecked(True)
        self.assertTrue(page.is_modified())
        self.assertTrue(page.save_data())
        self.assertEqual(fake.values["ChatShorthand"], "True")
        again = MacroEditorPage(fake)
        self.assertTrue(again.cb_chat.isChecked())
        self.assertEqual(again.value_of("ChatShorthand"), True)
        self.assertIs(again.control_for("ChatShorthand"), again.cb_chat)
        again.restore_defaults()
        self.assertFalse(again.cb_chat.isChecked())

    def test_the_terminal_switch_is_off_saved_and_hidden_with_the_chat_switch(self):
        fake = FakeDBusHandler({"ChatShorthand": "True"})
        page = MacroEditorPage(fake)
        self.assertFalse(page.cb_chat_terminals.isChecked())
        page.cb_chat_terminals.setChecked(True)
        self.assertTrue(page.save_data())
        self.assertEqual(fake.values["ChatShorthandInTerminals"], "True")
        again = MacroEditorPage(fake)
        self.assertTrue(again.cb_chat_terminals.isChecked())
        self.assertFalse(again._hinted["ChatShorthandInTerminals"].isHidden())
        again.cb_chat.setChecked(False)
        self.assertTrue(again._hinted["ChatShorthandInTerminals"].isHidden())

    def test_the_switch_does_not_wait_for_the_macro_switch(self):
        page = MacroEditorPage(FakeDBusHandler())
        page.cb_enable.setChecked(False)
        self.assertTrue(shown(page.chat_offer_button))
        self.assertFalse(shown(page.input_time_format))
        page.cb_chat.setChecked(True)
        self.assertTrue(page.cb_chat.isEnabled())
        self.assertTrue(shown(page.cb_chat))

    def test_the_terminal_keys_to_try_follow_the_input_method(self):
        engine = FakeDBusHandler()
        page = MacroEditorPage(engine)
        page.refresh_status()
        self.assertIn("xin hcaof → xin chào", page._terminal_keys.text())
        engine.values["InputMethod"] = "VNI"
        page.refresh_status()
        self.assertEqual(page._terminal_keys.text(), "cd ko → cd không    hoc5 snih → học sinh")
        with mock.patch("core.page_status.read", return_value=None):
            page.refresh_status()
        self.assertIn("hoc5 snih", page._terminal_keys.text())

    def test_the_switch_says_what_it_does(self):
        page = MacroEditorPage(FakeDBusHandler())
        hints = [label.text() for label in page.findChildren(QLabel)]
        self.assertIn("ko → không    dc → được", hints)
        labels = [x for x in page.findChildren(QLabel) if "Learn more" in x.text()]
        self.assertEqual(len(labels), 2)
        for label in labels:
            label.linkActivated.emit("more")
        self.assertEqual(
            [label.text() for label in labels],
            [
                "Backspace right after the space gives back what you typed."
                " To keep one as typed, turn off Expand for it in the macro list.",
                "For chatting in a terminal app, in Gõ Sen. Commands get them too."
                " Two keys swapped or one too many are fixed when sure.",
            ],
        )

    def test_one_table_holds_the_users_macros_then_the_built_in_ones(self):
        page = self.page(engine_with_macros(kept=["ko"], macros=[("kg", "khô gà")]))
        self.assertEqual(
            self.rows(page),
            [
                ("kg", "khô gà", "Yours", False),
                ("ae", "anh em", "Built-in", True),
                ("dc", "được", "Built-in", True),
                ("ko", "không", "Built-in", False),
            ],
        )
        self.assertEqual(page.count_line.text(), "1 yours · 3 built-in, 1 turned off")
        self.assertFalse(page.table.item(0, EXPAND).flags() & Qt.ItemIsUserCheckable)
        self.assertEqual(page.table.item(1, EXPAND).data(Qt.AccessibleTextRole), "Expand ae")
        self.assertTrue(page.chat_why.isHidden())

    def test_the_built_in_rows_are_never_saved(self):
        fake = engine_with_macros(kept=["ko"], macros=[("kg", "khô gà")])
        page = self.page(fake)
        self.assertFalse(page.is_modified())
        self.assertTrue(page.is_modified_from_default())
        page.upsert_row("hn", "Hà Nội")
        self.assertTrue(page.save_data())
        self.assertEqual(
            fake.sub_configs["ngosen-macro"],
            [{"Key": "kg", "Value": "khô gà"}, {"Key": "hn", "Value": "Hà Nội"}],
        )
        # A new macro goes after the user's own and before the built-in ones.
        self.assertEqual([row[0] for row in self.rows(page)], ["kg", "hn", "ae", "dc", "ko"])
        page.table.item(self.row_of(page, "ae"), EXPAND).setCheckState(Qt.Unchecked)
        self.assertFalse(page.is_modified())
        page.restore_defaults()
        self.assertEqual([row[0] for row in self.rows(page)], ["ae", "dc", "ko"])
        self.assertFalse(page.is_modified_from_default())
        self.assertTrue(page.save_data())
        self.assertEqual(fake.sub_configs["ngosen-macro"], [])

    def test_a_macro_cannot_move_among_the_built_in_rows(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà"), ("hn", "Hà Nội")]))
        page.table.selectRow(1)
        self.assertTrue(page.btn_up.isEnabled())
        self.assertFalse(page.btn_down.isEnabled())
        page.on_move_down()
        self.assertEqual([row[0] for row in self.rows(page)][:3], ["kg", "hn", "ae"])

    def test_a_built_in_row_cannot_be_removed_or_moved(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà")]))
        self.assertTrue(page.builtin_hint.isHidden())
        row = self.row_of(page, "dc")
        page.table.selectRow(row)
        page.on_row_selected(row, KEY)
        self.assertFalse(page.btn_remove.isEnabled())
        self.assertFalse(page.btn_up.isEnabled())
        self.assertFalse(page.btn_down.isEnabled())
        self.assertFalse(page.builtin_hint.isHidden())
        self.assertIn("cannot be removed", page.builtin_hint.text())
        page.on_remove()
        self.assertEqual(page.table.rowCount(), 4)
        # The boxes hold the abbreviation, so Add makes a macro of the user's.
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("dc", "được"))
        self.assertEqual(page.btn_add.text(), "Add")
        page.table.selectRow(0)
        self.assertTrue(page.btn_remove.isEnabled())
        self.assertTrue(page.builtin_hint.isHidden())

    def test_a_macro_of_the_users_hides_the_built_in_one(self):
        fake = engine_with_macros()
        page = self.page(fake)
        row = self.row_of(page, "dc")
        self.assertTrue(page.table.item(row, EXPAND).flags() & Qt.ItemIsEnabled)
        page.input_key.setText("DC")
        page.input_val.setText("đi chơi")
        page.on_add()
        row = self.row_of(page, "dc")
        self.assertEqual(page.table.item(row, SOURCE).text(), "Built-in · your macro is used")
        self.assertFalse(page.table.item(row, EXPAND).flags() & Qt.ItemIsEnabled)
        self.assertTrue(self.muted(page, row))
        self.assertFalse(self.muted(page, self.row_of(page, "ae")))
        page.table.selectRow(self.row_of(page, "DC", builtin=False))
        page.on_remove()
        row = self.row_of(page, "dc")
        self.assertEqual(page.table.item(row, SOURCE).text(), "Built-in")
        self.assertTrue(page.table.item(row, EXPAND).flags() & Qt.ItemIsEnabled)

    def test_the_filter_and_search_cover_both_kinds(self):
        page = self.page(engine_with_macros(kept=["ko"], macros=[("kg", "khô gà")]))
        filters = {page.filter_box.itemData(i): i for i in range(page.filter_box.count())}
        self.assertEqual(
            [page.filter_box.itemText(i) for i in range(page.filter_box.count())],
            ["All", "Yours", "Built-in", "Turned off"],
        )
        page.filter_box.setCurrentIndex(filters["off"])
        self.assertEqual(self.shown_keys(page), ["ko"])
        page.filter_box.setCurrentIndex(filters["mine"])
        self.assertEqual(self.shown_keys(page), ["kg"])
        page.filter_box.setCurrentIndex(filters["builtin"])
        self.assertEqual(self.shown_keys(page), ["ae", "dc", "ko"])
        page.filter_box.setCurrentIndex(filters["all"])
        page.search_input.setText("KHÔ")
        self.assertEqual(self.shown_keys(page), ["kg", "ko"])

    def test_unticking_keeps_it_as_typed_and_undo_expands_it_again(self):
        fake = engine_with_macros()
        page = self.page(fake)
        row = self.row_of(page, "ko")
        page.table.item(row, EXPAND).setCheckState(Qt.Unchecked)
        self.assertEqual(fake.asked[-1], ("KeepShorthandAsTyped", "ko"))
        self.assertEqual(fake.kept, {"ko"})
        text, error, undo = self.messages[-1]
        self.assertEqual((text, error), ("Saved “ko”: kept as typed.", False))
        self.assertEqual(page.count_line.text(), "0 yours · 3 built-in, 1 turned off")
        self.assertTrue(undo())
        self.assertEqual(fake.asked[-1], ("ExpandShorthandAgain", "ko"))
        self.assertEqual(fake.kept, set())
        self.assertEqual(page.table.item(row, EXPAND).checkState(), Qt.Checked)
        self.assertEqual(len(self.messages), 1)

    def test_ticking_expands_it_again(self):
        fake = engine_with_macros(kept=["ko"])
        page = self.page(fake)
        page.table.item(self.row_of(page, "ko"), EXPAND).setCheckState(Qt.Checked)
        self.assertEqual(fake.asked[-1], ("ExpandShorthandAgain", "ko"))
        self.assertEqual(self.messages[-1][:2], ("Saved “ko”: expands.", False))
        self.assertEqual(page.count_line.text(), "0 yours · 3 built-in")

    def test_a_change_ngosen_refused_turns_back_and_says_why(self):
        page = self.page(engine_with_macros(kept=["ko"], refuses="Permission denied"))
        row = self.row_of(page, "ko")
        page.table.item(row, EXPAND).setCheckState(Qt.Checked)
        self.assertEqual(self.messages, [("Could not change “ko”: Permission denied", True, None)])
        self.assertEqual(page.table.item(row, EXPAND).checkState(), Qt.Unchecked)

    def test_a_refused_keep_shows_what_ngosen_holds(self):
        fake = engine_with_macros(refuses="No space left on device", holds=True)
        page = self.page(fake)
        row = self.row_of(page, "ko")
        page.table.item(row, EXPAND).setCheckState(Qt.Unchecked)
        self.assertEqual(
            self.messages[-1][:2], ("Could not change “ko”: No space left on device", True)
        )
        self.assertEqual(page.table.item(row, EXPAND).checkState(), Qt.Unchecked)
        self.assertEqual(page.count_line.text(), "0 yours · 3 built-in, 1 turned off")

    def test_a_refused_change_shows_the_whole_list_read_again(self):
        fake = engine_with_macros(refuses="Permission denied")
        page = self.page(fake)
        # Another window kept "dc" meanwhile; the retry after the refusal reads that.
        fake.kept.add("dc")
        page.table.item(self.row_of(page, "ko"), EXPAND).setCheckState(Qt.Unchecked)
        self.assertEqual(
            page.table.item(self.row_of(page, "dc"), EXPAND).checkState(), Qt.Unchecked
        )
        filters = {page.filter_box.itemData(i): i for i in range(page.filter_box.count())}
        page.filter_box.setCurrentIndex(filters["off"])
        self.assertEqual(self.shown_keys(page), ["dc"])

    def test_a_change_keeps_the_scroll(self):
        macros = [(f"m{i:02d}", f"value {i}") for i in range(40)]
        page = self.page(engine_with_macros(macros=macros))
        page.resize(700, 500)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        page.table.scrollToBottom()
        app.processEvents()
        bar = page.table.verticalScrollBar()
        scrolled = bar.value()
        self.assertGreater(scrolled, 0)
        page.table.item(self.row_of(page, "ko"), EXPAND).setCheckState(Qt.Unchecked)
        app.processEvents()
        self.assertEqual(self.messages[-1][:2], ("Saved “ko”: kept as typed.", False))
        self.assertEqual(bar.value(), scrolled)

    def test_a_refused_change_keeps_the_rows_and_the_scroll(self):
        macros = [(f"m{i:02d}", f"value {i}") for i in range(40)]
        page = self.page(engine_with_macros(macros=macros, refuses="Permission denied"))
        page.resize(700, 500)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        page.table.scrollToBottom()
        app.processEvents()
        row = self.row_of(page, "ko")
        item = page.table.item(row, KEY)
        # Making the row current may scroll it into view; measure after that.
        page.table.setCurrentCell(row, VALUE)
        app.processEvents()
        bar = page.table.verticalScrollBar()
        scrolled = bar.value()
        self.assertGreater(scrolled, 0)
        page.table.item(row, EXPAND).setCheckState(Qt.Unchecked)
        self.assertEqual(self.messages[-1][:2], ("Could not change “ko”: Permission denied", True))
        self.assertEqual(page.table.item(row, EXPAND).checkState(), Qt.Checked)
        self.assertIs(page.table.item(row, KEY), item)
        self.assertEqual(bar.value(), scrolled)

    def test_a_refused_change_that_finds_no_built_ins_empties_the_list(self):
        fake = engine_with_macros(refuses="Permission denied")
        page = self.page(fake)
        listing = fake.call_ngosen
        fake.call_ngosen = lambda method, *args: (
            "" if method == "ChatShorthandList" else listing(method, *args)
        )
        page.table.item(self.row_of(page, "ko"), EXPAND).setCheckState(Qt.Unchecked)
        self.assertEqual(page.table.rowCount(), 0)
        self.assertEqual(page.count_line.text(), "0 yours · 0 built-in")

    def test_a_filter_drops_the_rows_it_hides_from_the_selection(self):
        fake = engine_with_macros(macros=[("kg", "khô gà")])
        page = self.page(fake)
        filters = {page.filter_box.itemData(i): i for i in range(page.filter_box.count())}
        page.table.selectRow(0)
        page.filter_box.setCurrentIndex(filters["builtin"])
        self.assertEqual(page.table.selectionModel().selectedRows(), [])
        self.assertFalse(page.table.isRowHidden(page.table.currentRow()))
        self.assertFalse(page.btn_remove.isEnabled())
        page.on_remove()
        self.assertEqual(self.rows(page)[0][0], "kg")
        page.filter_box.setCurrentIndex(filters["all"])
        page.table.setCurrentCell(self.row_of(page, "ae"), KEY)
        page.filter_box.setCurrentIndex(filters["mine"])
        asked = len(fake.asked)
        QTest.keyClick(page.table, Qt.Key_Space)
        self.assertEqual(len(fake.asked), asked)

    def test_a_switched_off_macro_does_not_hide_the_built_in_one(self):
        page = self.page(engine_with_macros(macros=[("dc", "đi chơi")]))
        page.cb_enable.setChecked(False)
        row = self.row_of(page, "dc")
        self.assertEqual(page.table.item(row, SOURCE).text(), "Built-in")
        self.assertTrue(page.table.item(row, EXPAND).flags() & Qt.ItemIsEnabled)
        page.cb_enable.setChecked(True)
        self.assertEqual(page.table.item(row, SOURCE).text(), "Built-in · your macro is used")

    def test_a_macro_for_english_typing_leaves_the_built_in_one_in_use(self):
        fake = engine_with_macros()
        fake.sub_configs["ngosen-macro"] = [{"Key": "dc", "Value": "DC", "Scope": "English"}]
        page = self.page(fake)
        row = self.row_of(page, "dc")
        self.assertEqual(page.table.item(row, SOURCE).text(), "Built-in")
        self.assertTrue(page.table.item(row, EXPAND).flags() & Qt.ItemIsEnabled)

    def test_space_ticks_expand_from_any_cell_of_the_row(self):
        fake = engine_with_macros(macros=[("kg", "khô gà")])
        page = self.page(fake)
        row = self.row_of(page, "ae")
        page.table.setCurrentCell(row, VALUE)
        QTest.keyClick(page.table, Qt.Key_Space)
        self.assertEqual(fake.asked[-1], ("KeepShorthandAsTyped", "ae"))
        self.assertEqual(page.table.item(row, EXPAND).checkState(), Qt.Unchecked)
        asked = len(fake.asked)
        page.table.setCurrentCell(0, KEY)
        QTest.keyClick(page.table, Qt.Key_Space)
        self.assertEqual(len(fake.asked), asked)

    def test_clicking_expand_leaves_the_editor_alone(self):
        fake = engine_with_macros(macros=[("kg", "khô gà")])
        page = self.page(fake)
        page.resize(700, 600)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        page.input_key.setText("hn")
        page.input_val.setText("Hà Nội")
        row = self.row_of(page, "ae")
        page.table.scrollToItem(page.table.item(row, EXPAND))
        cell = page.table.visualItemRect(page.table.item(row, EXPAND))
        QTest.mouseClick(page.table.viewport(), Qt.LeftButton, Qt.NoModifier, cell.center())
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("hn", "Hà Nội"))
        value = page.table.visualItemRect(page.table.item(row, VALUE))
        QTest.mouseClick(page.table.viewport(), Qt.LeftButton, Qt.NoModifier, value.center())
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("ae", "anh em"))

    def test_remove_skips_the_rows_the_search_hides(self):
        page = self.page(engine_with_macros(macros=[("zq1", "x"), ("mm", "y"), ("zq2", "z")]))
        page.search_input.setText("zq")
        page.table.setCurrentCell(0, KEY)
        QTest.keyClick(page.table, Qt.Key_Down, Qt.ShiftModifier)
        self.assertTrue(page.btn_remove.isEnabled())
        page.btn_remove.click()
        self.assertEqual([row[0] for row in self.rows(page)[: page._own_rows()]], ["mm"])

    def test_select_all_under_yours_removes_only_your_macros(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà"), ("hn", "Hà Nội")]))
        filters = {page.filter_box.itemData(i): i for i in range(page.filter_box.count())}
        page.filter_box.setCurrentIndex(filters["mine"])
        page.table.setCurrentCell(0, KEY)
        QTest.keyClick(page.table, Qt.Key_A, Qt.ControlModifier)
        self.assertTrue(page.btn_remove.isEnabled())
        self.assertFalse(page.builtin_hint.isVisibleTo(page))
        builtin = page.table.rowCount() - page._own_rows()
        page.btn_remove.click()
        self.assertEqual(page._own_rows(), 0)
        self.assertEqual(page.table.rowCount(), builtin)

    def test_tabbing_into_the_table_keeps_the_draft(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà")]))
        page.show()
        self.addCleanup(page.close)
        page.activateWindow()
        app.processEvents()
        page.input_key.setText("hn")
        page.input_val.setText("Hà Nội")
        page.table.setFocus(Qt.TabFocusReason)
        app.processEvents()
        self.assertIs(app.focusWidget(), page.table)
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("hn", "Hà Nội"))
        QTest.keyClick(page.table, Qt.Key_Down)
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("hn", "Hà Nội"))
        QTest.keyClick(page.table, Qt.Key_Return)
        row = page.table.currentRow()
        self.assertEqual(page.input_key.text(), page.table.item(row, KEY).text())

    def test_enter_loads_the_only_search_hit(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà"), ("hn", "Hà Nội")]))
        page.show()
        self.addCleanup(page.close)
        page.activateWindow()
        page.search_input.setText("Hà Nội")
        page.table.setFocus(Qt.TabFocusReason)
        app.processEvents()
        QTest.keyClick(page.table, Qt.Key_Return)
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("hn", "Hà Nội"))

    def test_ctrl_down_leaves_move_down_to_the_selected_row(self):
        macros = [("aa", "AA"), ("bb", "BB"), ("cc", "CC")]
        page = self.page(engine_with_macros(macros=macros))
        page.table.selectRow(0)
        QTest.keyClick(page.table, Qt.Key_Down, Qt.ControlModifier)
        self.assertEqual(page.table.currentRow(), 1)
        self.assertFalse(page.btn_down.isEnabled())
        page.on_move_down()
        self.assertEqual([row[0] for row in self.rows(page)[:3]], ["aa", "bb", "cc"])

    def test_move_down_keeps_the_draft(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà"), ("hn", "Hà Nội")]))
        page.table.selectRow(0)
        page.on_row_selected(0, KEY)
        page.input_val.setText("khô gà xé")
        page.btn_down.click()
        self.assertEqual(page.table.item(1, KEY).text(), "kg")
        self.assertEqual((page.input_key.text(), page.input_val.text()), ("kg", "khô gà xé"))

    def test_tab_stops_at_the_table_and_goes_on(self):
        page = self.page(engine_with_macros())
        page.show()
        self.addCleanup(page.close)
        page.activateWindow()
        page.search_input.setFocus()
        page.table.setFocus()
        app.processEvents()
        self.assertIs(app.focusWidget(), page.table)
        QTest.keyClick(app.focusWidget(), Qt.Key_Tab)
        self.assertIsNot(app.focusWidget(), page.table)

    def test_the_switches_mute_only_their_own_rows(self):
        page = self.page(engine_with_macros(macros=[("kg", "khô gà")]))
        builtin = self.row_of(page, "ae")
        self.assertFalse(self.muted(page, 0) or self.muted(page, builtin))
        page.cb_chat.setChecked(False)
        self.assertFalse(self.muted(page, 0))
        self.assertTrue(self.muted(page, builtin))
        # Lists the user writes stay usable while their switch is off.
        self.assertTrue(page.table.item(builtin, EXPAND).flags() & Qt.ItemIsEnabled)
        page.cb_chat.setChecked(True)
        page.cb_enable.setChecked(False)
        self.assertTrue(self.muted(page, 0))
        self.assertFalse(self.muted(page, builtin))

    def test_without_a_running_ngosen_only_the_users_macros_show(self):
        page = self.page(
            FakeDBusHandler(sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "x"}]})
        )
        self.assertEqual(page.table.rowCount(), 1)
        self.assertFalse(page.chat_why.isHidden())
        self.assertEqual(page.chat_why.text(), NOT_RUNNING_LINE)
        self.assertEqual(page.count_line.text(), "1 yours")

    def test_the_list_follows_the_engine(self):
        fake = engine_with_macros()
        page = self.page(fake)
        fake.kept.add("dc")
        page.refresh_status()
        self.assertFalse(self.rows(page)[self.row_of(page, "dc")][3])
        page.chat.dbus = FakeDBusHandler()
        page.refresh_status()
        self.assertEqual(page.table.rowCount(), 0)
        self.assertEqual(page.chat_why.text(), NOT_RUNNING_LINE)

    def test_the_macro_switch_does_not_ask_the_engine(self):
        fake = ChatEngine()
        page = self.page(fake)
        asked = len(fake.asked)
        page.cb_enable.setChecked(False)
        self.assertEqual(len(fake.asked), asked)

    def test_the_lines_about_the_list_are_not_settings_to_find(self):
        page = self.page(engine_with_macros())
        for line in (page.count_line, page.builtin_hint, page.chat_why):
            self.assertFalse(line.searchable)

    def test_new_texts_have_a_vietnamese_text(self):
        po = os.path.join(os.path.dirname(__file__), "..", "..", "po", "vi.po")
        with open(po, encoding="utf-8") as f:
            text = f.read()
        for msgid in (
            "Backspace right after the space gives back what you typed.",
            "To keep one as typed, turn off Expand for it in the macro list.",
            "Expand",
            "Expand {}",
            "Source",
            "Show:",
            "All",
            "Yours",
            "Built-in",
            "Turned off",
            "Built-in · your macro is used",
            "Built-in · kept as typed",
            "{} yours",
            "{} yours · {} built-in",
            "{} yours · {} built-in, {} turned off",
            chat_shorthand.BUILTIN_HINT,
            "Could not change “{}”: {}",
            "Saved “{}”: expands.",
            "Saved “{}”: kept as typed.",
            "Could not read the abbreviations: {}",
            "Chat abbreviations",
            NOT_RUNNING_LINE,
            "Ngó Sen did not answer. Try again.",
        ):
            self.assertRegex(text, f'msgid "{re.escape(msgid)}"\\nmsgstr "[^"]+"', msgid)
        for gone in ("View the list", "Kept as typed: {}.", "Expand again"):
            self.assertNotIn(f'msgid "{gone}"', text)


if __name__ == "__main__":
    unittest.main()
