# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import re
import tempfile
import unittest
from unittest import mock

# isort: off
from support import FakeDBusHandler, app, shown
from qtpy.QtCore import QPoint, QPointF, Qt
from qtpy.QtGui import QWheelEvent
from qtpy.QtWidgets import (
    QAbstractButton,
    QComboBox,
    QLabel,
    QLineEdit,
    QScrollArea,
    QStyleFactory,
)
from ui.main_window import NgoSenSettingsWindow
from ui.pages.macro_editor import SCOPE, MacroEditorPage

from core import macros

# isort: on


class AutoCapitalsTest(unittest.TestCase):
    def test_words_and_searches_ask_for_no_automatic_capitals(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        macro_page = MacroEditorPage(FakeDBusHandler())
        for entry in (
            window.search_field,
            macro_page.input_key,
            macro_page.input_val,
            macro_page.search_input,
        ):
            with self.subTest(entry=entry.placeholderText()):
                self.assertTrue(entry.inputMethodHints() & Qt.ImhNoAutoUppercase)
                self.assertTrue(entry.inputMethodHints() & Qt.ImhPreferLowercase)


class WordsTest(unittest.TestCase):
    def setUp(self):
        self.page = MacroEditorPage(FakeDBusHandler())

    def test_the_formats_show_what_they_produce(self):
        for combo, key in (
            (self.page.input_time_format, "TimeFormat"),
            (self.page.input_date_format, "DateFormat"),
        ):
            shown = [combo.itemText(i) for i in range(combo.count())]
            self.assertEqual(shown, [macros.EXAMPLES[f] for f in macros.FORMATS[key]])
            self.assertFalse([text for text in shown if "%" in text])

    def test_each_format_saves_its_own_value(self):
        fake = FakeDBusHandler()
        page = MacroEditorPage(fake)
        for name, key in (("input_time_format", "TimeFormat"), ("input_date_format", "DateFormat")):
            combo = getattr(page, name)
            for value in macros.FORMATS[key]:
                combo.setCurrentIndex(combo.findData(value))
                self.assertTrue(page.save_data())
                self.assertEqual(fake.values[key], value)
                self.assertEqual(getattr(MacroEditorPage(fake), name).currentData(), value)

    def test_the_editor_labels_match_the_table(self):
        texts = [label.text() for label in self.page.findChildren(QLabel)]
        self.assertIn("Abbreviation:", texts)
        self.assertIn("Expanded Text:", texts)
        self.assertNotIn("Key:", texts)

    def test_the_editor_labels_lead_to_their_boxes(self):
        buddies = {label.text(): label.buddy() for label in self.page.findChildren(QLabel)}
        self.assertIs(buddies["Abbreviation:"], self.page.input_key)
        self.assertIs(buddies["Expanded Text:"], self.page.input_val)

    def test_the_hint_hides_with_its_switch(self):
        hints = [
            label
            for label in self.page.findChildren(QLabel)
            if label.text().startswith("Macros support")
        ]
        self.assertEqual(len(hints), 1)
        self.page.cb_enable.setChecked(False)
        self.assertFalse(shown(hints[0]))
        self.page.cb_enable.setChecked(True)
        self.assertTrue(shown(hints[0]))

    def test_new_texts_have_a_vietnamese_text(self):
        po = os.path.join(os.path.dirname(__file__), "..", "..", "po", "vi.po")
        with open(po, encoding="utf-8") as f:
            text = f.read()
        for msgid in (
            "Abbreviation:",
            "Expanded Text:",
        ):
            self.assertRegex(text, f'msgid "{re.escape(msgid)}"\\nmsgstr "[^"]+"')


def wheel_down(widget):
    center = QPointF(widget.rect().center())
    event = QWheelEvent(
        center,
        QPointF(widget.mapToGlobal(widget.rect().center())),
        QPoint(0, 0),
        QPoint(0, -120),
        Qt.NoButton,
        Qt.NoModifier,
        Qt.NoScrollPhase,
        False,
    )
    app.sendEvent(widget, event)
    return event


class FileTest(unittest.TestCase):
    """Adding macros from a Unikey file and saving them to one."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        own = [{"Key": "bt", "Value": "bít"}, {"Key": "hn", "Value": "Hà Nội"}]
        self.fake = FakeDBusHandler({}, {"ngosen-macro": own})
        self.page = MacroEditorPage(self.fake)
        self.messages = []
        # Outside a window the page is its own window, so it takes the messages itself.
        self.page.show_page_message = lambda text, **kw: self.messages.append((text, kw))

    def file(self, text, name="ukmacro.txt"):
        path = os.path.join(self.folder, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def saved(self):
        return {e["Key"]: e["Value"] for e in self.fake.sub_configs["ngosen-macro"]}

    def test_adds_new_macros_and_keeps_the_users_text(self):
        self.page.import_from(self.file("bt:biết\nkq:kết quả\nsk:sức khỏe\n"))
        self.assertEqual(
            self.saved(), {"bt": "bít", "hn": "Hà Nội", "kq": "kết quả", "sk": "sức khỏe"}
        )
        text, kw = self.messages[-1]
        self.assertIn("Added 2 macros from “ukmacro.txt”.", text)
        self.assertIn("bt", text)
        label, use_file = kw["action"]
        use_file()
        self.assertEqual(self.saved()["bt"], "biết")
        # Undo after taking the file's text gives the user's text back.
        self.assertTrue(self.messages[-1][1]["undo"]())
        self.assertEqual(self.saved()["bt"], "bít")

    def scoped_page(self):
        rows = [
            {"Key": "bt", "Value": "bít", "Scope": "Vietnamese"},
            {"Key": "who", "Value": "WHO", "Scope": "English"},
        ]
        self.fake = FakeDBusHandler({}, {"ngosen-macro": rows})
        page = MacroEditorPage(self.fake)
        page.show_page_message = lambda text, **kw: self.messages.append((text, kw))
        return page

    def test_a_file_and_its_text_keep_every_scope(self):
        page = self.scoped_page()
        page.import_from(self.file(";ngosen english kq\nbt:biết\nkq:kết quả\n"))
        wanted = [
            {"Key": "bt", "Value": "bít", "Scope": "Vietnamese"},
            {"Key": "who", "Value": "WHO", "Scope": "English"},
            {"Key": "kq", "Value": "kết quả", "Scope": "English"},
        ]
        self.assertEqual(self.fake.sub_configs["ngosen-macro"], wanted)
        self.messages[-1][1]["action"][1]()
        wanted[0] = {"Key": "bt", "Value": "biết", "Scope": "Vietnamese"}
        self.assertEqual(self.fake.sub_configs["ngosen-macro"], wanted)
        self.assertTrue(self.messages[-1][1]["undo"]())
        wanted[0] = {"Key": "bt", "Value": "bít", "Scope": "Vietnamese"}
        self.assertEqual(self.fake.sub_configs["ngosen-macro"], wanted)

    def test_editing_and_moving_a_row_keep_its_scope(self):
        page = self.scoped_page()
        page.upsert_row("BT", "biết")
        page.table.selectRow(1)
        page.on_move_up()
        self.assertTrue(page.save_data())
        self.assertEqual(
            self.fake.sub_configs["ngosen-macro"],
            [
                {"Key": "who", "Value": "WHO", "Scope": "English"},
                {"Key": "bt", "Value": "biết", "Scope": "Vietnamese"},
            ],
        )

    def test_a_new_macro_takes_the_scope_picked(self):
        page = self.page
        page.input_key.setText("who")
        page.input_val.setText("WHO")
        page.input_scope.setCurrentIndex(page.input_scope.findData("English"))
        page.on_add()
        self.assertTrue(page.save_data())
        self.assertEqual(
            self.fake.sub_configs["ngosen-macro"][-1],
            {"Key": "who", "Value": "WHO", "Scope": "English"},
        )
        self.assertEqual(page.input_scope.currentData(), "Both")
        self.assertEqual(page.table.item(2, SCOPE).text(), "Typing English")

    def test_typing_the_key_of_a_macro_shows_its_scope_and_update_changes_it(self):
        page = self.scoped_page()
        page.input_key.setText("WHO")
        self.assertEqual(page.input_scope.currentData(), "English")
        page.input_val.setText("WHO")
        page.input_scope.setCurrentIndex(page.input_scope.findData("Both"))
        page.on_add()
        self.assertTrue(page.save_data())
        self.assertEqual(self.fake.sub_configs["ngosen-macro"][1], {"Key": "who", "Value": "WHO"})
        self.assertEqual(page.table.item(1, SCOPE).text(), "Both")

    def test_correcting_a_new_key_keeps_the_scope_picked(self):
        page = self.page
        page.input_key.setText("whoo")
        page.input_scope.setCurrentIndex(page.input_scope.findData("English"))
        page.input_key.setText("who")
        self.assertEqual(page.input_scope.currentData(), "English")

    def test_leaving_the_key_of_a_macro_drops_the_scope_it_showed(self):
        page = self.scoped_page()
        page.input_key.setText("who")
        page.input_key.setText("whom")
        self.assertEqual(page.input_scope.currentData(), "Both")

    def test_picking_a_row_shows_its_scope_though_its_key_is_already_typed(self):
        page = self.scoped_page()
        page.input_key.setText("who")
        page.upsert_row("who", "WHO", scope="Vietnamese")
        page.on_row_selected(1, 1)
        self.assertEqual(page.input_scope.currentData(), "Vietnamese")

    def test_an_install_that_keeps_macros_off_in_english_says_what_both_does(self):
        self.assertEqual(self.page.scope_hint.text(), macros.SCOPE_HINT)
        self.fake = FakeDBusHandler({"EnableMacroInOffMode": "False"}, {"ngosen-macro": []})
        page = MacroEditorPage(self.fake)
        page.load_data()
        self.assertEqual(page.scope_hint.text(), macros.SCOPE_HINT_KEPT_OFF)

    def test_a_scope_waits_for_a_restart_when_the_running_engine_drops_it(self):
        self.fake.symbols_scoped = False
        errors = []
        with mock.patch("sys.excepthook", lambda *e: errors.append(e)):
            page = MacroEditorPage(self.fake)
        self.assertEqual(errors, [])
        page.load_data()
        self.assertIn("Restart fcitx5", page.scope_hint.text())
        page.input_key.setText("who")
        page.input_val.setText("WHO")
        self.assertTrue(page.btn_add.isEnabled())
        page.input_scope.setCurrentIndex(page.input_scope.findData("English"))
        self.assertFalse(page.btn_add.isEnabled())
        self.assertFalse(page.read_again())

        self.fake.symbols_scoped = True
        self.assertTrue(page.read_again())
        self.assertEqual(page.scope_hint.text(), macros.SCOPE_HINT)
        self.assertTrue(page.btn_add.isEnabled())
        self.assertEqual(page.input_scope.currentData(), "English")

    def test_a_restart_during_an_edit_shows_the_scope_the_new_engine_gave(self):
        old = {"Key": ">=", "Value": "≥"}
        self.fake = FakeDBusHandler(sub_configs={"ngosen-macro": [old]})
        self.fake.symbols_scoped = False
        page = MacroEditorPage(self.fake)
        page.load_data()
        page.on_row_selected(0, 1)

        self.fake.symbols_scoped = True
        self.fake.sub_configs["ngosen-macro"] = [{**old, "Scope": "Vietnamese"}]
        self.assertTrue(page.read_again())
        self.assertEqual(page.input_scope.currentData(), "Vietnamese")

    def test_a_file_with_scopes_waits_for_a_restart_when_the_running_engine_drops_them(self):
        self.fake.symbols_scoped = False
        page = MacroEditorPage(self.fake)
        page.load_data()
        before = self.saved()
        messages = []
        page._page_message = lambda text, **_kw: messages.append(text)
        page.import_from(self.file(";ngosen english who\nwho:WHO\nbt:biết\n"))
        self.assertEqual(self.saved(), before)
        self.assertEqual(messages, [macros.older_engine_text()])

        page.import_from(self.file("who:WHO\nbt:biết\n"))
        self.assertEqual(self.saved()["who"], "WHO")

        self.fake.symbols_scoped = True
        page.import_from(self.file(";ngosen english usa\nusa:United States\n"))
        self.assertEqual(self.fake.sub_configs["ngosen-macro"][-1]["Scope"], "English")

    def test_a_scoped_file_is_written_for_unikey(self):
        page = self.scoped_page()
        path = os.path.join(self.folder, "out.txt")
        page.export_to(path)
        with open(path, encoding="utf-8") as f:
            self.assertEqual(
                f.read().splitlines()[1:],
                [";ngosen vietnamese bt", ";ngosen english who", "bt:bít", "who:WHO"],
            )

    def test_undo_takes_back_the_whole_file(self):
        self.page.import_from(self.file("kq:kết quả\nsk:sức khỏe\n"))
        self.assertIsNone(self.messages[-1][1]["action"])
        self.assertTrue(self.messages[-1][1]["undo"]())
        self.assertEqual(self.saved(), {"bt": "bít", "hn": "Hà Nội"})
        self.assertEqual(self.page._own_rows(), 2)

    def test_a_file_with_nothing_new_changes_nothing(self):
        self.page.import_from(self.file("hn:Hà Nội\n"))
        text, kw = self.messages[-1]
        self.assertIn("already have every macro", text)
        self.assertIsNone(kw.get("undo"))
        # Cut to one line, it would lose the skipped lines it lists.
        self.assertTrue(kw.get("keep"))

    def test_a_file_that_only_differs_adds_nothing_but_offers_its_text(self):
        self.page.import_from(self.file("bt:biết\n"))
        text, kw = self.messages[-1]
        self.assertIn("Nothing to add", text)
        self.assertIsNone(kw.get("undo"))
        kw["action"][1]()
        self.assertEqual(self.saved(), {"bt": "biết", "hn": "Hà Nội"})

    def test_a_bad_file_shows_why_and_changes_nothing(self):
        self.page.import_from(os.path.join(self.folder, "missing.txt"))
        self.page.import_from(self.file("shopping list\n", "notes.txt"))
        self.assertTrue(all(kw["error"] for _text, kw in self.messages))
        self.assertIn("No macros found in “notes.txt”", self.messages[-1][0])
        self.assertEqual(self.page._own_rows(), 2)

    def test_a_failed_save_leaves_the_table_as_it_was(self):
        refuse = []
        real = self.fake.set_sub_config_list
        self.fake.set_sub_config_list = lambda *args: not refuse and real(*args)
        refuse.append(True)
        self.page.import_from(self.file("kq:kết quả\n"))
        self.assertTrue(self.messages[-1][1]["error"])
        self.assertEqual(self.page._own_rows(), 2)
        # Nothing waits to be saved, so the window cannot write the file's rows later.
        self.assertFalse(self.page.is_modified())

    def test_skipped_lines_are_named_even_with_nothing_new(self):
        self.page.import_from(self.file("hn:Hà Nội\nđ.t:điện thoại\n"))
        self.assertIn("2", self.messages[-1][0].split("macro:")[-1])

    def enter(self, key, value):
        self.page.input_key.setText(key)
        self.page.input_val.setText(value)
        self.page.input_val.returnPressed.emit()

    def test_enter_adds_what_the_add_button_would(self):
        for key in ("g.h", "#dc", ";;"):
            self.enter(key, "text")
            self.assertIsNotNone(self.page._find_row_by_key(key), key)

    def test_enter_adds_no_key_the_add_button_refuses(self):
        # A colon splits the key when an exported list is imported again.
        for key in ("đ.t", "g:h", "# dc"):
            self.enter(key, "text")
            self.assertIsNone(self.page._find_row_by_key(key), key)

    def test_a_refused_key_says_why_under_the_box(self):
        self.assertTrue(self.page.key_note.isHidden())
        self.page.input_key.setText("g:h")
        self.assertFalse(self.page.key_note.isHidden())
        self.assertIn("no spaces or colons", self.page.key_note.text())
        self.page.input_key.setText("gh")
        self.assertTrue(self.page.key_note.isHidden())

    def test_the_add_button_follows_a_key_the_file_added(self):
        self.page.input_key.setText("kq")
        self.page.import_from(self.file("kq:kết quả\n"))
        self.assertEqual(self.page.btn_add.text(), "Update")

    def test_saves_the_users_macros_for_unikey(self):
        path = os.path.join(self.folder, "out.txt")
        self.page.export_to(path)
        with open(path, encoding="utf-8") as f:
            self.assertEqual(f.read().splitlines()[1:], ["bt:bít", "hn:Hà Nội"])
        # GNOME's toast shows one line, so the message must fit one.
        self.assertEqual(self.messages[-1][0], "Saved 2 macros to “out.txt”.")

    def test_saving_waits_for_a_macro(self):
        page = MacroEditorPage(FakeDBusHandler())
        self.assertFalse(page.btn_export.isEnabled())
        self.assertIn("ukmacro.txt", page.file_hint.text())
        self.assertTrue(shown(page.file_hint))
        self.assertTrue(self.page.btn_export.isEnabled())
        self.assertFalse(shown(self.page.file_hint))


class WheelTest(unittest.TestCase):
    def test_the_wheel_changes_no_combo_box_in_the_window(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        window._build_all_pages()
        combos = [c for c in window.findChildren(QComboBox) if c.count() > 1 and c.isEnabled()]
        self.assertGreater(len(combos), 3)
        for combo in combos:
            combo.setCurrentIndex(0)
            wheel_down(combo)
            self.assertEqual(combo.currentIndex(), 0, combo)

    def test_a_format_box_leaves_the_wheel_to_the_page(self):
        page = MacroEditorPage(FakeDBusHandler())
        self.assertFalse(wheel_down(page.input_time_format).isAccepted())


class ScrollTest(unittest.TestCase):
    def test_the_format_boxes_take_a_row_each(self):
        page = MacroEditorPage(FakeDBusHandler())
        page.resize(550, 400)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        self.assertGreater(page.input_date_format.y(), page.input_time_format.y())

    def test_the_entry_boxes_show_their_whole_hint_at_the_smallest_window(self):
        page = MacroEditorPage(FakeDBusHandler())
        page.resize(550, 400)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        for box in (page.input_key, page.input_val):
            with self.subTest(hint=box.placeholderText()):
                hint = box.fontMetrics().horizontalAdvance(box.placeholderText())
                self.assertGreaterEqual(box.width(), hint + 24)

    def test_every_control_can_be_reached_at_the_smallest_window(self):
        self.assert_every_control_can_be_reached()

    @unittest.skipUnless("Breeze" in QStyleFactory.keys(), "Breeze style is not installed")
    def test_every_control_can_be_reached_on_the_wider_kde_style(self):
        previous_font = app.font()
        previous_style = app.style().objectName()
        self.addCleanup(app.setFont, previous_font)
        self.addCleanup(app.setStyle, previous_style)
        app.setStyle("Breeze")
        font = app.font()
        font.setPointSize(10)
        app.setFont(font)
        self.assert_every_control_can_be_reached()

    def assert_every_control_can_be_reached(self):
        page = MacroEditorPage(FakeDBusHandler())
        # The window's minimum size less the sidebar and the bottom bar.
        page.resize(550, 400)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        scroll = page.findChild(QScrollArea)
        self.assertGreater(scroll.widget().height(), scroll.viewport().height())
        self.assertFalse(scroll.horizontalScrollBar().isVisible())
        for kind in (QAbstractButton, QComboBox, QLineEdit):
            for widget in page.findChildren(kind):
                if widget.isVisibleTo(page):
                    scroll.ensureWidgetVisible(widget)
                    app.processEvents()
                    self.assertFalse(widget.visibleRegion().isEmpty(), widget)


if __name__ == "__main__":
    unittest.main()
