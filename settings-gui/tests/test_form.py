# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import time
import unittest
from unittest import mock

from core.catalog import MODE_BUTTON_ORDER, MODE_HINTS
from qtpy.QtCore import QEvent, QModelIndex, QPoint, QRect, Qt
from qtpy.QtGui import QKeyEvent
from qtpy.QtTest import QTest
from qtpy.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QFormLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QMessageBox,
    QPushButton,
    QStyle,
    QWidget,
)
from support import FakeDBusHandler, app
from ui import toolkit_switch
from ui.components import SingleKeyCaptureWidget
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import (
    HINTS,
    MENU_ENTRIES,
    NARROW_WIDTH,
    SETTINGS_MAP,
    DynamicSettingsPage,
    SettingsCategory,
)


def form_of(page):
    app.sendPostedEvents(None, QEvent.DeferredDelete)
    return page.findChild(QFormLayout)


def row_labels(form):
    labels = []
    for row in range(form.rowCount()):
        item = form.itemAt(row, QFormLayout.LabelRole)
        if item and isinstance(item.widget(), QLabel) and item.widget().text():
            labels.append(item.widget().text())
    return labels


class TypingPageTest(unittest.TestCase):
    def setUp(self):
        self.page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.TYPING)

    def test_common_settings_come_first(self):
        self.assertEqual(
            row_labels(form_of(self.page))[:3], ["Mode:", "Input Method:", "Output Charset:"]
        )

    def test_groups_keep_their_order(self):
        labels = row_labels(form_of(self.page))
        groups = ["Fixing words:", "Tone marks:", "Teencode:"]
        self.assertEqual([label for label in labels if label in groups], groups)

    def test_a_group_of_combo_boxes_shows_its_name_above_them(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.QUICK)
        self.assertEqual(
            row_labels(form_of(page)),
            [
                "Typing keys:",
                "Type w to Produce ư:",
                "Type [ -> ơ, ] -> ư, { -> Ơ, } -> Ư:",
                "Short typing:",
                "Punctuation and capitals:",
                "Macros:",
                "Try it:",
            ],
        )

    def test_hint_sits_under_its_setting(self):
        cb = next(
            c for c in self.page.findChildren(QCheckBox) if c.text() == "Auto Restore Invalid Words"
        )
        hints = [w.text() for w in cb.parentWidget().findChildren(QLabel)]
        self.assertIn("Typing windows still gives windows.", hints)

    def test_hints_take_one_line(self):
        # Wide enough for these hints beside the labels with any font.
        self.page.resize(1000, 900)
        self.page.show()
        app.processEvents()
        hints = [
            label
            for label in self.page.findChildren(QLabel)
            if label.text()
            in (
                "Typing windows still gives windows.",
                "Tone marks can also go at the end of the word.",
            )
        ]
        self.assertEqual(len(hints), 2)
        for hint in hints:
            self.assertLess(hint.height(), 2 * hint.fontMetrics().lineSpacing(), hint.text())

    def test_long_hint_wraps_instead_of_scrolling(self):
        # Narrow enough to wrap whether the labels sit beside or above the fields.
        self.page.resize(600, 900)
        self.page.show()
        app.processEvents()
        hint = next(
            label
            for label in self.page.findChildren(QLabel)
            if label.text().startswith("z in Telex (0 in VNI)")
        )
        self.assertGreaterEqual(hint.height(), 2 * hint.fontMetrics().lineSpacing())
        # The page may still scroll for other reasons; the hint must not be what forces it.
        one_line = hint.fontMetrics().boundingRect(hint.text()).width()
        self.assertLess(hint.minimumSizeHint().width(), one_line)

    def test_has_a_field_to_try_typing(self):
        form = form_of(self.page)
        last = form.itemAt(form.rowCount() - 1, QFormLayout.FieldRole).widget()
        self.assertIsInstance(last, QLineEdit)

    def test_labels_go_above_fields_in_a_narrow_window(self):
        self.page.resize(500, 600)
        self.page.show()
        app.processEvents()
        self.assertEqual(form_of(self.page).rowWrapPolicy(), QFormLayout.WrapAllRows)
        self.page.resize(1400, 600)
        app.processEvents()
        self.assertEqual(form_of(self.page).rowWrapPolicy(), QFormLayout.DontWrapRows)

    def test_a_page_sized_wide_while_hidden_lays_out_side_by_side_once_shown(self):
        # A page shown narrow once, then sized wide while another page is in front of it: its
        # scroll area is not laid out again until it is shown.
        self.page.resize(500, 600)
        self.page.show()
        app.processEvents()
        self.assertEqual(form_of(self.page).rowWrapPolicy(), QFormLayout.WrapAllRows)
        self.page.hide()
        self.page.resize(1400, 600)
        app.processEvents()
        self.page.show()
        app.processEvents()
        app.processEvents()
        self.assertEqual(form_of(self.page).rowWrapPolicy(), QFormLayout.DontWrapRows)

    def test_a_page_wrapped_while_hidden_measures_again_once_shown(self):
        # While hidden it measured against its old viewport; on screen it needs more than it has.
        page = self.page
        page._side_by_side_needs = lambda: (
            page.width() + 50 if page.isVisible() else page.scroll.viewport().width()
        )
        narrow_width = mock.patch("ui.pages.dynamic_settings.NARROW_WIDTH", 0)
        narrow_width.start()
        self.addCleanup(narrow_width.stop)
        page.resize(900, 600)
        page._update_wrap_policy()
        self.assertEqual(form_of(page).rowWrapPolicy(), QFormLayout.WrapAllRows)
        page.show()
        app.processEvents()
        self.assertEqual(form_of(page).rowWrapPolicy(), QFormLayout.WrapAllRows)
        page._update_wrap_policy()
        self.assertEqual(form_of(page).rowWrapPolicy(), QFormLayout.WrapAllRows)

    def test_a_failed_reload_leaves_nothing_to_measure(self):
        self.page.show()
        app.processEvents()
        with mock.patch.object(self.page.model, "load", return_value=False):
            self.page.load_config()
        app.sendPostedEvents(None, QEvent.DeferredDelete)
        # Shown again later, the page measures; the deleted form must not be reached.
        self.page._update_wrap_policy()

    def test_labels_go_above_fields_when_larger_text_does_not_fit(self):
        def shown(scale, width):
            page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.TYPING)
            self.addCleanup(page.close)
            font = page.font()
            font.setPointSizeF(font.pointSizeF() * scale)
            page.setFont(font)
            page.resize(width, 600)
            page.show()
            app.processEvents()
            return page

        # Just room for normal text, since how wide it is depends on the font.
        wide = shown(1.0, 1600)
        scroll_bar = wide.style().pixelMetric(QStyle.PM_ScrollBarExtent)
        width = max(NARROW_WIDTH, wide._side_by_side_width + scroll_bar) + 10
        self.assertEqual(form_of(shown(1.0, width)).rowWrapPolicy(), QFormLayout.DontWrapRows)
        self.assertEqual(form_of(shown(1.4, width)).rowWrapPolicy(), QFormLayout.WrapAllRows)


class ModesPageTest(unittest.TestCase):
    def test_mode_keys_fit_in_the_list(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.MODES)
        page.resize(800, 600)
        page.show()
        for _ in range(3):
            app.processEvents()
        for modes in page.findChildren(QListWidget, "ModeList"):
            view = modes.viewport()
            for button in modes.findChildren(SingleKeyCaptureWidget):
                corner = button.mapTo(view, button.rect().bottomRight())
                self.assertLessEqual(corner.x(), view.width())

    def modes_page(self, values=None, sub_configs=None):
        with tempfile.TemporaryDirectory() as config:
            os.makedirs(os.path.join(config, "fcitx5", "conf"))
            with open(os.path.join(config, "fcitx5", "conf", "ngosen-vim-apps.conf"), "w") as f:
                f.write("code\n")
            with mock.patch.dict(os.environ, {"XDG_CONFIG_HOME": config}):
                fake = FakeDBusHandler(values=values, sub_configs=sub_configs)
                return fake, DynamicSettingsPage(fake, category=SettingsCategory.MODES)

    def test_each_switch_says_which_apps_have_it(self):
        _fake, page = self.modes_page(sub_configs={"emoji_apps": [{"App": "zalo"}]})
        status = {mode: label.text() for mode, label in page._mode_status.items()}
        self.assertEqual(status["Emoji"], "On in zalo")
        self.assertEqual(status["Vim"], "On in code")
        self.assertEqual(status["Latex"], "Not on in any app.")
        self.assertNotIn("Sen", status)

    def test_long_app_names_fit_a_narrow_window(self):
        apps = [{"App": f"org.example.LongApplicationName{n}"} for n in range(3)]
        _fake, page = self.modes_page(sub_configs={"emoji_apps": apps})
        page.resize(750, 900)
        page.show()
        for _ in range(5):
            app.processEvents()
        status = page._mode_status["Emoji"]
        self.assertIn("LongApplicationName2", status.text())
        needed = status.fontMetrics().boundingRect(
            0, 0, status.width(), 10000, Qt.TextWordWrap, status.text()
        )
        self.assertLessEqual(needed.height(), status.height())

    def test_a_switch_the_menu_leaves_out_says_why_and_opens_the_setting(self):
        fake, page = self.modes_page(
            values={"EmojiSuggestions": "False", "AutoNonVnRestore": "True", "FixTypos": "True"}
        )
        page.show()
        shown = {m: (n.isVisibleTo(page), t.text()) for m, (n, t) in page._mode_notes.items()}
        self.assertEqual(
            shown["Emoji"], (True, "Not in the mode menu while Suggest emoji while typing is off.")
        )
        self.assertEqual(shown["Teencode"], (False, ""))
        self.assertEqual(shown["Suggest"], (False, ""))
        window = mock.Mock()
        with mock.patch.object(page, "window", return_value=window):
            page._open_hidden_setting("Emoji")
        window.open_setting.assert_called_once_with("EmojiSuggestions")
        fake.values["EmojiSuggestions"] = "True"
        page.refresh_status()
        self.assertFalse(page._mode_notes["Emoji"][0].isVisibleTo(page))

    default_order = ["Sen", "Preedit", "Off", "Emoji", "Suggest", "Teencode", "Vim", "Latex"]

    @staticmethod
    def shown_order(page):
        return [lw.item(i).data(Qt.UserRole) for lw in page.list_widgets for i in range(lw.count())]

    def keyboard_page(self):
        fake = FakeDBusHandler()
        page = DynamicSettingsPage(fake, category=SettingsCategory.MODES)
        page.show()
        page.activateWindow()
        QApplication.setActiveWindow(page)
        app.processEvents()
        self.addCleanup(page.close)
        return fake, page

    def test_alt_arrows_move_a_mode_and_keep_focus(self):
        fake, page = self.keyboard_page()
        shown = page._controls["ShowModeEmoji"]
        shown.setFocus()
        QTest.keyClick(shown, Qt.Key_Down, Qt.AltModifier)
        self.assertTrue(page.save_data())
        self.assertEqual(
            fake.values["ModeOrder"], "Sen,Preedit,Off,Suggest,Emoji,Teencode,Vim,Latex"
        )
        self.assertIs(QApplication.focusWidget(), shown)
        key = page._controls["ShortcutEmoji"]
        key.setFocus()
        QTest.keyClick(key, Qt.Key_Up, Qt.AltModifier)
        QTest.keyClick(key, Qt.Key_Up, Qt.AltModifier)
        self.assertTrue(page.save_data())
        self.assertEqual(
            fake.values["ModeOrder"], "Sen,Preedit,Off,Emoji,Suggest,Teencode,Vim,Latex"
        )
        self.assertIs(QApplication.focusWidget(), key)

    def test_alt_down_stops_at_the_end_of_its_group(self):
        _fake, page = self.keyboard_page()
        QTest.keyClick(page._controls["ShowModeOff"], Qt.Key_Down, Qt.AltModifier)
        self.assertEqual(self.shown_order(page), self.default_order)

    def test_alt_down_while_recording_a_key_moves_nothing(self):
        _fake, page = self.keyboard_page()
        key = page._controls["ShortcutEmoji"]
        key.setChecked(True)
        QTest.keyClick(key, Qt.Key_Down, Qt.AltModifier)
        self.assertEqual(self.shown_order(page), self.default_order)

    def test_a_held_arrow_after_recording_moves_nothing(self):
        _fake, page = self.keyboard_page()
        key = page._controls["ShortcutEmoji"]
        key.setChecked(True)
        QTest.keyPress(key, Qt.Key_Down, Qt.AltModifier)
        self.assertEqual(key.current_key, "Down")
        repeat = QKeyEvent(QEvent.KeyPress, Qt.Key_Down, Qt.AltModifier, "", True)
        QApplication.sendEvent(key, repeat)
        self.assertEqual(self.shown_order(page), self.default_order)

    def test_a_moved_mode_is_scrolled_into_view(self):
        _fake, page = self.keyboard_page()
        page.resize(600, 395)
        app.processEvents()
        shown = page._controls["ShowModeEmoji"]
        viewport = page.scroll.viewport()
        # Emoji's checkbox sits on the bottom edge, so a step down leaves the view.
        top = shown.mapTo(page.scroll.widget(), QPoint(0, 0)).y()
        page.scroll.verticalScrollBar().setValue(top + shown.height() - viewport.height())
        app.processEvents()
        shown.setFocus()
        QTest.keyClick(shown, Qt.Key_Down, Qt.AltModifier)
        app.processEvents()
        where = QRect(shown.mapTo(viewport, QPoint(0, 0)), shown.size())
        self.assertTrue(viewport.rect().contains(where), where)

    def test_tab_follows_the_new_order(self):
        fake = FakeDBusHandler(values={"EmojiSuggestions": "False"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.MODES)
        page.show()
        page.activateWindow()
        QApplication.setActiveWindow(page)
        app.processEvents()
        self.addCleanup(page.close)
        QTest.keyClick(page._controls["ShowModeEmoji"], Qt.Key_Down, Qt.AltModifier)
        app.processEvents()
        stops = [
            control
            for list_widget in page.list_widgets
            for i in range(list_widget.count())
            for control in list_widget.itemWidget(list_widget.item(i)).findChildren(QWidget)
            if control.isVisibleTo(page) and control.focusPolicy() & Qt.TabFocus
        ]
        self.assertIn("Open setting", [c.text() for c in stops if isinstance(c, QPushButton)])
        for key, step in ((Qt.Key_Tab, 1), (Qt.Key_Backtab, -1)):
            walk = stops if step == 1 else stops[::-1]
            walk[0].setFocus()
            for expected in walk[1:]:
                QTest.keyClick(QApplication.focusWidget(), key)
                self.assertIs(QApplication.focusWidget(), expected)

    def test_a_tall_window_keeps_the_hints_at_their_height(self):
        # A maximized window has room to spare, which went into the hints under the mode list.
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        window.resize(1000, 1700)
        window.show()
        window.show_page("modes")
        for _ in range(30):
            app.processEvents()
        lists = [w for w in window.findChildren(QListWidget, "ModeList") if w.isVisible()]
        self.assertEqual(len(lists), 2)
        for modes in lists:
            card = modes.parentWidget()
            for label in [x for x in card.findChildren(QLabel) if x.parentWidget() is card]:
                self.assertLessEqual(label.height(), label.heightForWidth(label.width()) + 4)


def wait_until(condition, seconds=5):
    """Runs the event loop until condition() holds, for work handed back from a thread."""
    deadline = time.monotonic() + seconds
    while not condition():
        if time.monotonic() > deadline:
            raise AssertionError("timed out")
        app.processEvents()
        time.sleep(0.01)


class AppearancePageTest(unittest.TestCase):
    def setUp(self):
        self.fake = FakeDBusHandler({"ShowMenuCharset": "True"})
        self.page = DynamicSettingsPage(self.fake, category=SettingsCategory.APPEARANCE)

    def test_language_stays_first(self):
        self.assertEqual(row_labels(form_of(self.page))[0], "Interface Language:")

    def menu_checkbox(self, text):
        return next(c for c in self.page.findChildren(QCheckBox) if c.text() == text)

    def test_switching_reopens_in_gtk_when_it_is_installed(self):
        button = self.page.control_for("SettingsToolkit")
        self.assertEqual(button.text(), "Switch to GTK…")
        offer = mock.Mock(ready=True, target="gtk")
        with (
            mock.patch("ui.toolkit_switch.Offer", return_value=offer),
            mock.patch("ui.toolkit_switch.switch", return_value=True) as switch,
            mock.patch.object(self.page, "close") as close,
        ):
            button.click()
            self.assertFalse(button.isEnabled())
            wait_until(lambda: close.called)
        switch.assert_called_once_with(self.page.model, "gtk")
        self.assertTrue(button.isEnabled())

    def test_a_window_that_still_cannot_load_after_installing_is_reported(self):
        offer = mock.Mock(install_argv=["true"], command="sudo true")
        offer.name = "GTK"
        offer.installed_now.return_value = False
        button = self.page.control_for("SettingsToolkit")
        with (
            mock.patch("ui.toolkit_switch.switch") as switch,
            mock.patch("ui.toolkit_switch._failed") as failed,
        ):
            toolkit_switch._install(button, self.page.model, offer)
            wait_until(lambda: failed.called)
        switch.assert_not_called()

    def test_pkexec_without_an_agent_shows_the_command(self):
        offer = mock.Mock(install_argv=["sh", "-c", "exit 127"], command="sudo true")
        offer.name = "GTK"
        button = self.page.control_for("SettingsToolkit")
        with mock.patch("ui.toolkit_switch._failed") as failed:
            toolkit_switch._install(button, self.page.model, offer)
            wait_until(lambda: failed.called)
        offer.installed_now.assert_not_called()

    def test_a_closed_password_prompt_changes_nothing(self):
        offer = mock.Mock(install_argv=["sh", "-c", "exit 126"])
        offer.name = "GTK"
        button = self.page.control_for("SettingsToolkit")
        with mock.patch("ui.toolkit_switch._failed") as failed:
            toolkit_switch._install(button, self.page.model, offer)
            wait_until(lambda: button.isEnabled())
        failed.assert_not_called()
        offer.installed_now.assert_not_called()

    def test_a_missing_window_lists_its_packages_first(self):
        offer = mock.Mock(ready=False, installable=True, runnable=True, packages=("a", "b"))
        offer.name = "GTK"
        offer.download_size.return_value = None
        with (
            mock.patch("ui.toolkit_switch.Offer", return_value=offer),
            mock.patch("ui.toolkit_switch.switch") as switch,
        ):
            self.page.control_for("SettingsToolkit").click()
            wait_until(lambda: self.page.findChild(QMessageBox))
        box = self.page.findChild(QMessageBox)
        self.assertIn("a, b", box.informativeText())
        self.assertIn("Install", [b.text() for b in box.buttons()])
        switch.assert_not_called()
        box.close()

    def test_menu_entries_follow_the_tray_icon(self):
        labels = row_labels(form_of(self.page))
        self.assertLess(labels.index("Tray icon:"), labels.index("Show in the tray menu:"))

    def test_checkboxes_name_the_menu_entries(self):
        texts = [c.text() for c in self.page.findChildren(QCheckBox)]
        for name in ("Input Method", "Charset", "Custom Dictionary"):
            self.assertIn(name, texts)
        self.assertNotIn("Show Charset in the tray menu", texts)

    def test_tray_preview_follows_the_icon_settings(self):
        preview = self.page.findChild(QLabel, "TrayIconPreview")
        self.assertIsNotNone(preview)
        self.assertEqual(self.page._tray_icon_names()[0], ("fcitx-ngosen", "fcitx-ngosen-off"))
        self.assertFalse(preview.pixmap().isNull())
        drawn = preview.pixmap().cacheKey()
        self.page.update_config("TrayIconSize", "Large")
        self.assertEqual(
            self.page._tray_icon_names()[0], ("fcitx-ngosen-large", "fcitx-ngosen-off-large")
        )
        self.assertNotEqual(preview.pixmap().cacheKey(), drawn)
        drawn = preview.pixmap().cacheKey()
        self.page.update_config("TrayIconKind", "V / E")
        self.assertNotEqual(preview.pixmap().cacheKey(), drawn)
        self.page.update_config("IconTheme", "Light")
        self.assertEqual(
            self.page._tray_icon_names(),
            (("fcitx-ngosen-default-black", "fcitx-ngosen-off-default-black"), False),
        )
        self.page.update_config("IconTheme", "Dark")
        self.assertEqual(
            self.page._tray_icon_names(),
            (("fcitx-ngosen-default", "fcitx-ngosen-off-default"), True),
        )

    def test_language_comes_first_and_names_itself(self):
        form = form_of(self.page)
        self.assertEqual(row_labels(form)[0], "Interface Language:")
        field = form.itemAt(0, QFormLayout.FieldRole).widget()
        combo = field if isinstance(field, QComboBox) else field.findChild(QComboBox)
        self.assertEqual(
            [combo.itemText(i) for i in range(combo.count())], ["Tiếng Việt", "English"]
        )
        self.assertEqual(combo.currentData(), "Vietnamese")
        combo.setCurrentIndex(1)
        self.assertEqual(self.page.modified_values["UiLanguage"], "English")

    def test_unticking_hides_the_entry(self):
        self.menu_checkbox("Charset").click()
        self.assertEqual(self.page.modified_values["ShowMenuCharset"], "False")
        self.assertEqual(self.page.change_label(), "Show Charset in the tray menu")


class SidebarTest(unittest.TestCase):
    def test_general_is_merged_into_typing(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        titles = [window.sidebar.item(r).text() for r in range(window.sidebar.count())]
        self.assertNotIn("General", titles)
        self.assertEqual(titles[0], "Typing")


def vietnamese_catalog():
    """msgid → msgstr from po/vi.po, joining continued lines."""
    path = os.path.join(os.path.dirname(__file__), "..", "..", "po", "vi.po")
    entries, field = {}, None
    msgid = msgstr = ""
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line.startswith("msgid "):
                if msgid:
                    entries[msgid] = msgstr
                field, msgid, msgstr = "id", line[7:-1], ""
            elif line.startswith("msgstr "):
                field, msgstr = "str", line[8:-1]
            elif line.startswith('"') and field == "id":
                msgid += line[1:-1]
            elif line.startswith('"') and field == "str":
                msgstr += line[1:-1]
    if msgid:
        entries[msgid] = msgstr
    return {k.replace('\\"', '"'): v for k, v in entries.items()}


class ModeHintTest(unittest.TestCase):
    def page(self, fake=None):
        return DynamicSettingsPage(fake or FakeDBusHandler(), category=SettingsCategory.TYPING)

    def button(self, page, mode):
        return page._mode_buttons[mode]

    def test_the_line_says_what_the_picked_mode_does(self):
        page = self.page()
        for mode in MODE_BUTTON_ORDER:
            with self.subTest(mode=mode):
                self.button(page, mode).click()
                self.assertEqual(page._mode_hint.text(), MODE_HINTS[mode])

    def test_the_line_opens_on_the_saved_mode(self):
        page = self.page(FakeDBusHandler({"Mode": "Preedit"}))
        self.assertEqual(page._mode_hint.text(), MODE_HINTS["Preedit"])

    def test_the_line_grows_and_shrinks_with_its_text(self):
        page = self.page()
        page.resize(420, 500)
        page.show()
        self.addCleanup(page.close)
        heights = {}
        for mode in ("Sen", "Preedit", "Sen"):
            self.button(page, mode).click()
            app.processEvents()
            heights.setdefault(mode, []).append(page._mode_hint.height())
        self.assertGreater(heights["Preedit"][0], heights["Sen"][0])
        self.assertEqual(heights["Sen"][0], heights["Sen"][1])

    def test_a_mode_saved_outside_the_window_moves_the_button_and_the_line(self):
        fake = FakeDBusHandler()
        page = self.page(fake)
        fake.values["Mode"] = "Preedit"
        page.refresh_status()
        self.assertTrue(self.button(page, "Preedit").isChecked())
        self.assertEqual(page._mode_hint.text(), MODE_HINTS["Preedit"])

    def test_fixing_saved_outside_the_window_shows_and_unlocks(self):
        fake = FakeDBusHandler({"FixTypos": "False"})
        page = DynamicSettingsPage(fake, category=SettingsCategory.GUESSING)
        self.addCleanup(page.close)
        self.assertFalse(page.control_for("GuessInTerminals").isVisibleTo(page))
        fake.values["FixTypos"] = "True"
        page.refresh_status()
        self.assertTrue(page.control_for("FixTypos").isChecked())
        self.assertTrue(page.control_for("GuessInTerminals").isVisibleTo(page))

    def test_fixing_is_one_switch(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.GUESSING)
        self.addCleanup(page.close)
        for key in ("GuessFixStrength", "WideFixing"):
            self.assertIsNone(page.control_for(key), key)

    def test_a_saved_off_shows_as_the_sen_it_types(self):
        fake = FakeDBusHandler({"Mode": "OFF"})
        page = self.page(fake)
        self.assertTrue(self.button(page, "Sen").isChecked())
        self.assertEqual(page._mode_hint.text(), MODE_HINTS["Sen"])
        self.assertEqual(fake.values["Mode"], "OFF")

    def test_search_does_not_find_the_line(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        window.show()
        app.processEvents()
        window.search_field.setText("straight into the app")
        app.processEvents()
        box = window.search_results
        self.assertEqual([box.item(r).text() for r in range(box.count())], ["No settings found"])


class HintTest(unittest.TestCase):
    # The input method shows a typing example, the mode line follows the picked mode, the mode keys
    # share one line under their list, and the menu entries are named by their checkboxes.
    # The Vietnamese image's hint covers the English one below it.
    NO_HINT = {"InputMethod", "Mode", "TrayImageEnglish", *MENU_ENTRIES}

    def test_every_option_explains_itself(self):
        for category in (
            SettingsCategory.TYPING,
            SettingsCategory.GUESSING,
            SettingsCategory.SHORTCUTS,
            SettingsCategory.MODES,
            SettingsCategory.APPEARANCE,
        ):
            page = DynamicSettingsPage(FakeDBusHandler(), category=category)
            shown = {label.text() for label in page.findChildren(QLabel)}
            for keys in SETTINGS_MAP[category].values():
                for key in keys:
                    if key in self.NO_HINT or key.startswith("Shortcut"):
                        continue
                    with self.subTest(key=key):
                        self.assertIn(HINTS.get(key), shown)

    def test_every_mode_has_a_vietnamese_line(self):
        catalog = vietnamese_catalog()
        self.assertEqual(set(MODE_HINTS), set(MODE_BUTTON_ORDER))
        for mode, text in MODE_HINTS.items():
            with self.subTest(mode=mode):
                self.assertTrue(catalog.get(text), text)

    def test_mode_keys_say_when_they_work(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.MODES)
        shown = {label.text() for label in page.findChildren(QLabel)}
        self.assertIn(HINTS["ModeOrder"], shown)

    def mode_lists(self, values=None):
        handler = FakeDBusHandler(values=values)
        page = DynamicSettingsPage(handler, category=SettingsCategory.MODES)
        return handler, page, page.findChildren(QListWidget, "ModeList")

    def test_each_mode_group_has_its_own_list(self):
        _handler, _page, lists = self.mode_lists({"ModeOrder": "Emoji,Sen,Vim,Off,Preedit"})
        shown = [[lw.item(i).data(Qt.UserRole) for i in range(lw.count())] for lw in lists]
        self.assertEqual(
            shown, [["Sen", "Off", "Preedit"], ["Emoji", "Vim", "Suggest", "Teencode", "Latex"]]
        )

    def test_moving_a_switch_saves_both_lists(self):
        handler, page, (styles, switches) = self.mode_lists()
        self.assertTrue(switches.model().moveRow(QModelIndex(), 4, QModelIndex(), 0))
        self.assertTrue(page.save_data())
        self.assertEqual(
            handler.values["ModeOrder"], "Sen,Preedit,Off,Latex,Emoji,Suggest,Teencode,Vim"
        )

    def test_a_move_right_after_a_reload_saves_the_new_lists(self):
        handler, page, _lists = self.mode_lists()
        handler.values["ModeOrder"] = "Preedit,Sen,Off,Vim,Emoji,Suggest,Teencode,Latex"
        page.load_config()
        # The old lists are only deleted once the event loop runs.
        _styles, switches = page.list_widgets
        self.assertTrue(switches.model().moveRow(QModelIndex(), 0, QModelIndex(), 5))
        self.assertTrue(page.save_data())
        self.assertEqual(
            handler.values["ModeOrder"], "Preedit,Sen,Off,Emoji,Suggest,Teencode,Latex,Vim"
        )

    def test_the_key_button_fits_its_recording_label(self):
        catalog = vietnamese_catalog()
        with mock.patch("ui.components._", lambda text: catalog.get(text) or text):
            page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.MODES)
            page.show()
            self.addCleanup(page.close)
            # A larger font chosen after the page is built must still fit.
            font = page.font()
            font.setPointSize(16)
            page.setFont(font)
            key = page._controls["ShortcutEmoji"]
            key.setChecked(True)
            app.processEvents()
        label = next(label for label in key.findChildren(QLabel) if label.text().startswith("["))
        self.assertEqual(label.text(), "[ Nhấn phím... ]")
        self.assertGreaterEqual(label.width(), label.sizeHint().width())
        key.setChecked(False)
        self.assertEqual(key.width(), 100)

    def test_every_hint_has_a_vietnamese_line(self):
        catalog = vietnamese_catalog()
        for key, text in HINTS.items():
            with self.subTest(key=key):
                self.assertTrue(catalog.get(text), text)


if __name__ == "__main__":
    unittest.main()
