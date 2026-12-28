# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import time
import unittest
from unittest import mock

from core.catalog import EXAMPLES, MODE_BUTTON_ORDER, MODE_HINTS, MORE
from qtpy.QtCore import QEvent, Qt
from qtpy.QtTest import QTest
from qtpy.QtWidgets import (
    QApplication,
    QCheckBox,
    QFormLayout,
    QLabel,
    QLineEdit,
    QMessageBox,
    QStyle,
)
from support import FakeDBusHandler, app, opened, shown
from ui import toolkit_switch
from ui.main_window import NgoSenSettingsWindow
from ui.pages.dynamic_settings import (
    HINTS,
    NARROW_WIDTH,
    SETTINGS_MAP,
    DynamicSettingsPage,
    GroupHeader,
    HintLabel,
    SettingsCategory,
)

from core import catalog as catalog_module
from core import global_shortcut, key_savings, page_status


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

    def advanced(self):
        page = opened(DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.ADVANCED))
        self.addCleanup(page.close)
        return page

    def test_common_settings_come_first(self):
        labels = row_labels(form_of(self.page))
        self.assertEqual(labels[:2], ["Input Method:", "Switch Between English and Vietnamese:"])
        self.assertEqual(labels[-1], "Try it:")

    def test_the_lock_key_is_one_checkbox_that_names_the_key_in_use(self):
        fake = FakeDBusHandler({"LockWordModifier": "Shift"})
        page = opened(DynamicSettingsPage(fake, category=SettingsCategory.ADVANCED))
        box = page.control_for("LockWordModifier")
        self.assertEqual(box.text(), "Tap Shift to keep the word as typed")
        self.assertTrue(box.isChecked())
        box.setChecked(False)
        self.assertEqual(page.model.value_of("LockWordModifier"), "Disabled")
        box.setChecked(True)
        self.assertEqual(page.model.value_of("LockWordModifier"), "Ctrl")
        self.assertEqual(box.text(), "Tap Ctrl to keep the word as typed")
        self.assertTrue(page.save_data())
        self.assertEqual(fake.values["LockWordModifier"], "Ctrl")

    def test_groups_keep_their_order(self):
        page = self.advanced()
        headers = [header.accessibleName() for header in page.findChildren(GroupHeader)]
        groups = [group for group in SETTINGS_MAP[SettingsCategory.ADVANCED] if group != "Other"]
        self.assertEqual(headers, groups)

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
            ],
        )

    def test_hint_sits_under_its_setting(self):
        cb = next(
            c
            for c in self.advanced().findChildren(QCheckBox)
            if c.text() == "Auto Restore Invalid Words"
        )
        hints = [w.text() for w in cb.parentWidget().findChildren(QLabel)]
        self.assertIn("Typing google still gives google, not gôgle.", hints)

    def test_the_keys_to_try_are_on_a_line_of_their_own(self):
        page = self.advanced()
        for key, keys_to_try in EXAMPLES.items():
            if key not in page._fields:
                continue
            with self.subTest(key=key):
                example = page._examples[key]
                self.assertEqual(example.text(), keys_to_try)
                name = page.control_for(key).font()
                self.assertEqual(example.font().pixelSize(), name.pixelSize())
                self.assertEqual(example.font().pointSize(), name.pointSize())
                hints = [x for x in page._fields[key].findChildren(HintLabel) if x.text().strip()]
                for hint in hints:
                    self.assertNotIn("→", getattr(hint, "search_text", None) or hint.text())
        self.assertIn("RetoneSelection", page._examples)

    def test_the_keys_to_try_follow_the_input_method(self):
        page = DynamicSettingsPage(
            FakeDBusHandler({"InputMethod": "VNI"}), category=SettingsCategory.QUICK
        )
        self.assertEqual(page._examples["ShortFinals"].text(), "kho6g → không    ah → anh")
        self.assertEqual(page._examples["W2U"].text(), "nhw → như")
        engine = FakeDBusHandler()
        page = DynamicSettingsPage(engine, category=SettingsCategory.ADVANCED)
        self.assertEqual(page._examples["RetoneSelection"].text(), "nhanh + s → nhánh")
        engine.values["InputMethod"] = "VNI"
        page.refresh_status()
        self.assertEqual(page._examples["RetoneSelection"].text(), "nhanh + 1 → nhánh")
        self.assertIn("Press 1 again to get 1 back", page._method_hints["RetoneSelection"].text())
        self.assertEqual(page._examples["LockWordModifier"].text(), "tun4, Ctrl → tũn")

    def test_tab_reaches_the_link_of_a_hint_at_once(self):
        page = opened(self.advanced())
        self.addCleanup(page.close)
        page.show()
        QApplication.setActiveWindow(page)
        short = HINTS["GuessDiacritics"]
        hint = next(
            x for x in page.findChildren(QLabel) if getattr(x, "search_text", None) == short
        )
        page.control_for("GuessDiacritics").setFocus()
        QTest.keyClick(QApplication.focusWidget(), Qt.Key_Tab)
        self.assertIs(QApplication.focusWidget(), hint)
        QTest.keyClick(hint, Qt.Key_Return)
        self.assertEqual(hint.text(), f"{short} {MORE['GuessDiacritics']}")

    def test_the_restore_hint_follows_the_input_method(self):
        engine = FakeDBusHandler()
        page = opened(DynamicSettingsPage(engine, category=SettingsCategory.ADVANCED))
        self.addCleanup(page.close)
        hint = page._method_hints["AutoNonVnRestore"]
        self.assertEqual(hint.text(), "Typing google still gives google, not gôgle.")
        self.assertNotIn("AutoNonVnRestore", page._examples)
        engine.values["InputMethod"] = "VNI"
        page.refresh_status()
        self.assertEqual(hint.text(), "Typing iphone17 still gives iphone17, not iphoné7.")

    def test_hints_take_one_line(self):
        page = self.advanced()
        # Wide enough for these hints beside the labels with any font.
        page.resize(1000, 900)
        page.show()
        app.processEvents()
        hints = [
            label
            for label in page.findChildren(QLabel)
            if label.text() == "The tray menu changes at once, this window the next time it opens."
        ]
        self.assertEqual(len(hints), 1)
        for hint in hints:
            self.assertLess(hint.height(), 2 * hint.fontMetrics().lineSpacing(), hint.text())

    def test_long_hint_wraps_instead_of_scrolling(self):
        page = opened(DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.PER_APP))
        self.addCleanup(page.close)
        # Narrow enough to wrap whether the labels sit beside or above the fields.
        page.resize(600, 900)
        page.show()
        app.processEvents()
        hint = next(
            label
            for label in page.findChildren(QLabel)
            if label.text().startswith("Opens a menu to pick a mode")
        )
        self.assertGreaterEqual(hint.height(), 2 * hint.fontMetrics().lineSpacing())
        # The page may still scroll for other reasons; the hint must not be what forces it.
        one_line = hint.fontMetrics().boundingRect(hint.text()).width()
        self.assertLess(hint.minimumSizeHint().width(), one_line)

    def test_has_a_field_to_try_typing(self):
        form = form_of(self.page)
        rows = [
            form.itemAt(row, QFormLayout.FieldRole).widget()
            for row in range(form.rowCount())
            if form.itemAt(row, QFormLayout.LabelRole)
            and form.itemAt(row, QFormLayout.LabelRole).widget().text() == "Try it:"
        ]
        self.assertEqual(len(rows), 1)
        self.assertIsInstance(rows[0], QLineEdit)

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
        self.assertEqual(form_of(shown(2.0, width)).rowWrapPolicy(), QFormLayout.WrapAllRows)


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
        self.fake = FakeDBusHandler()
        self.page = opened(DynamicSettingsPage(self.fake, category=SettingsCategory.ADVANCED))

    def test_language_heads_the_look_of_the_window(self):
        form = self.page.form

        def row(key):
            return form.getWidgetPosition(self.page._fields[key])[0]

        self.assertLess(row("UiLanguage"), row("TrayIconKind"))
        headers = [header.accessibleName() for header in self.page.findChildren(GroupHeader)]
        self.assertEqual(headers[-1], "Appearance")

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

    def test_language_names_itself(self):
        combo = self.page.control_for("UiLanguage")
        self.assertEqual(
            [combo.itemText(i) for i in range(combo.count())], ["Tiếng Việt", "English"]
        )
        self.assertEqual(combo.currentData(), "Vietnamese")
        combo.setCurrentIndex(1)
        self.assertEqual(self.page.modified_values["UiLanguage"], "English")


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
    return {k.replace('\\"', '"').replace("\\\\", "\\"): v for k, v in entries.items()}


class ModeHintTest(unittest.TestCase):
    def page(self, fake=None):
        return opened(
            DynamicSettingsPage(fake or FakeDBusHandler(), category=SettingsCategory.ADVANCED)
        )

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

    def test_fixing_is_one_switch(self):
        page = opened(DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.ADVANCED))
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
    # The input method shows a typing example, the mode line follows the picked mode.
    # The Vietnamese image's hint covers the English one below it.
    # ConvertFrom's hint covers ConvertTo; the case choices name themselves.
    NO_HINT = {"InputMethod", "Mode", "TrayImageEnglish", "ConvertTo", "ConvertCase"}

    def test_every_option_explains_itself(self):
        for category in SETTINGS_MAP:
            page = DynamicSettingsPage(FakeDBusHandler(), category=category)
            # A per-app switch also names the apps it is on in, on a line of its own.
            labels = page.findChildren(QLabel)
            shown = {(getattr(x, "search_text", None) or x.text()).split("\n")[0] for x in labels}
            for keys in SETTINGS_MAP[category].values():
                for key in keys:
                    if key in self.NO_HINT:
                        continue
                    hint = page_status.hint(page.model, key) or EXAMPLES[key]
                    if key in key_savings.KEYS:
                        # These hints also say how many keys the setting saves.
                        hint = page_status.hint_with_saving(page.model, key)
                    with self.subTest(key=key):
                        self.assertIn(hint, shown)

    def test_a_long_hint_shows_the_rest_in_place(self):
        page = DynamicSettingsPage(FakeDBusHandler(), category=SettingsCategory.ADVANCED)
        short, more = HINTS["GuessDiacritics"], MORE["GuessDiacritics"]
        hint = next(
            x for x in page.findChildren(QLabel) if getattr(x, "search_text", None) == short
        )
        self.assertNotIn(more, hint.text())
        self.assertIn("Learn more", hint.text())
        hint.linkActivated.emit("more")
        self.assertEqual(hint.text(), f"{short} {more}")
        self.assertEqual(hint.focusPolicy(), Qt.NoFocus)

    def switch_key_hint(self, page):
        return next(
            x
            for x in page.findChildren(QLabel)
            if getattr(x, "search_text", None) == HINTS["ToggleKey"]
        )

    def test_the_switch_key_offers_a_desktop_shortcut_to_copy(self):
        guide = global_shortcut.Guide("More & how:", 'Alt+Z { spawn "x"; }')
        with mock.patch.object(global_shortcut, "guide", return_value=guide):
            page = DynamicSettingsPage(FakeDBusHandler())
            hint = self.switch_key_hint(page)
            self.assertNotIn("spawn", hint.text())
            hint.linkActivated.emit("more")
            self.assertIn("More &amp; how:", hint.text())
            self.assertIn("Alt+Z { spawn &quot;x&quot;; }", hint.text())
            hint.linkActivated.emit("copy")
        self.assertEqual(QApplication.clipboard().text(), guide.command)
        self.assertIn(">Copied</a>", hint.text())

    def test_the_open_guide_follows_the_switch_key(self):
        guides = [global_shortcut.Guide("How:", line) for line in ("Alt+Z", "Super+Z")]
        with mock.patch.object(global_shortcut, "guide", return_value=guides[0]) as guide:
            page = DynamicSettingsPage(FakeDBusHandler())
            hint = self.switch_key_hint(page)
            hint.linkActivated.emit("more")
            guide.return_value = guides[1]
            page.controls["ToggleKey"].textChanged.emit("Alt+Alt_L")
            self.assertIn("Super+Z", hint.text())
            self.assertNotIn("Alt+Z", hint.text())
            hint.linkActivated.emit("copy")
            self.assertEqual(QApplication.clipboard().text(), "Super+Z")
            # So does a change made in another window.
            guide.return_value = guides[0]
            page._show_values()
            self.assertIn("Alt+Z", hint.text())

    def test_the_switch_key_offers_nothing_without_the_command(self):
        with mock.patch.object(global_shortcut, "guide", return_value=None):
            page = DynamicSettingsPage(FakeDBusHandler())
        self.assertIn(HINTS["ToggleKey"], [x.text() for x in page.findChildren(QLabel)])

    def test_every_rest_of_a_hint_has_a_vietnamese_line(self):
        catalog = vietnamese_catalog()
        for key, text in MORE.items():
            with self.subTest(key=key):
                self.assertIn(key, HINTS)
                self.assertTrue(catalog.get(text), text)

    def test_languages_keep_their_own_names(self):
        with mock.patch.object(catalog_module, "_", side_effect=lambda text: f"<{text}>"):
            self.assertEqual(catalog_module.choice_name("UiLanguage", "English"), "English")
            self.assertEqual(catalog_module.choice_name("BiAnHints", "Off"), "<Never>")

    def test_every_mode_has_a_vietnamese_line(self):
        catalog = vietnamese_catalog()
        self.assertEqual(set(MODE_HINTS), set(MODE_BUTTON_ORDER))
        for mode, text in MODE_HINTS.items():
            with self.subTest(mode=mode):
                self.assertTrue(catalog.get(text), text)

    def test_every_hint_has_a_vietnamese_line(self):
        catalog = vietnamese_catalog()
        for key, text in HINTS.items():
            with self.subTest(key=key):
                self.assertTrue(catalog.get(text), text)


class FoldedGroupsTest(unittest.TestCase):
    def page(self, values=None):
        return DynamicSettingsPage(FakeDBusHandler(values), category=SettingsCategory.ADVANCED)

    def header(self, page, title):
        return next(h for h in page.findChildren(GroupHeader) if h.accessibleName() == title)

    def test_the_advanced_page_says_what_it_holds(self):
        texts = [label.text() for label in self.page().findChildren(QLabel)]
        self.assertIn("Settings you seldom need. Search finds every one of them.", texts)

    def test_the_advanced_page_opens_with_every_group_folded(self):
        page = self.page()
        self.assertFalse(any(h.isChecked() for h in page.findChildren(GroupHeader)))
        self.assertFalse(shown(page.control_for("OutputCharset")))
        self.assertEqual(
            self.header(page, "Mode and charset").text(), "Mode and charset · 2 settings"
        )
        self.header(page, "Mode and charset").click()
        self.assertTrue(shown(page.control_for("OutputCharset")))

    def test_no_folded_group_hides_a_single_setting(self):
        page = self.page()
        headers = [header.text() for header in page.findChildren(GroupHeader)]
        self.assertFalse([text for text in headers if text.endswith("· 1 setting")])
        self.assertTrue(shown(page.control_for("DoubleHyphenToEmDash")))
        (heading,) = (label for label in page.findChildren(QLabel) if label.text() == "Other")
        self.assertIs(heading.buddy(), page.control_for("DoubleHyphenToEmDash"))

    def test_opening_a_group_does_not_move_the_other_settings_sideways(self):
        page = self.page()
        page.resize(900, 700)
        page.show()
        self.addCleanup(page.close)
        app.processEvents()
        box = page.control_for("DoubleHyphenToEmDash")
        left = box.mapTo(page, box.rect().topLeft()).x()
        self.header(page, "Mode and charset").click()
        app.processEvents()
        self.assertEqual(box.mapTo(page, box.rect().topLeft()).x(), left)

    def test_a_locked_setting_stays_hidden_in_an_opened_group(self):
        page = self.page({"TrayIconKind": "V / E"})
        self.header(page, "Appearance").click()
        self.assertTrue(shown(page.control_for("TrayIconKind")))
        self.assertFalse(shown(page.control_for("TrayIconSize")))
        self.header(page, "Appearance").click()
        kind = page.control_for("TrayIconKind")
        kind.setCurrentIndex(kind.findData("Colour icon"))
        self.assertFalse(shown(page.control_for("TrayIconSize")))
        self.header(page, "Appearance").click()
        self.assertTrue(shown(page.control_for("TrayIconSize")))

    def test_an_opened_group_stays_open_after_the_defaults(self):
        page = self.page()
        self.header(page, "Mode and charset").click()
        page.restore_defaults()
        self.assertTrue(self.header(page, "Mode and charset").isChecked())
        self.assertTrue(shown(page.control_for("OutputCharset")))

    def test_opening_a_setting_opens_its_group(self):
        window = NgoSenSettingsWindow(dbus_handler=FakeDBusHandler())
        self.addCleanup(window.close)
        self.assertTrue(window.open_setting("OutputCharset"))
        page = window.show_page("advanced")
        self.assertTrue(self.header(page, "Mode and charset").isChecked())
        self.assertIs(window.focusWidget(), page.control_for("OutputCharset"))


if __name__ == "__main__":
    unittest.main()
