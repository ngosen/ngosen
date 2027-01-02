# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Dynamic Settings Page with Card-based Layout matching modern guidelines.
"""

import html
import os

from core.catalog import (
    CHOICE_NAMES,
    CONVERT_CHARSETS,
    DEPENDS,
    GROUP_LINES,
    GROUPS_WITH_NAME_LINE,
    HINTS,
    LEARNED_LINK,
    LEARNING_GROUP,
    LOOK_GROUP,
    MENU_GROUP,
    MODE_BUTTON_ORDER,
    MODE_HINTS,
    MORE,
    ON_OFF_ENUMS,
    OTHER_GROUP,
    PAGE_LINES,
    PAGE_LINKS,
    PAGE_TITLES,
    RETIRED_INPUT_METHODS,
    SETTINGS_MAP,
    SHORT_TYPING_GROUP,
    TRAY_IMAGE_BUTTONS,
    TRAY_IMAGE_KEYS,
    TRAY_KEYS,
    TYPING_EXAMPLES,
    VALUE_HINTS,
    VNI_HINTS,
    WEB_LINKS,
    SettingsCategory,
    bian_url,
    choice_name,
    group_size,
    offered_values,
    on_off_label,
    shown_mode,
    starts_folded,
)
from core.corrections import Corrections
from core.corrections import line as corrections_line
from core.dbus_handler import NgoSenDBusHandler
from core.learned import Learned
from core.settings_model import SettingsModel
from i18n import _
from qtpy.QtCore import QSize, Qt, QTimer, QUrl
from qtpy.QtGui import QDesktopServices, QGuiApplication, QIcon
from qtpy.QtWidgets import (
    QWIDGETSIZE_MAX,
    QButtonGroup,
    QCheckBox,
    QComboBox,
    QFileDialog,
    QFormLayout,
    QFrame,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QMessageBox,
    QPushButton,
    QScrollArea,
    QSizePolicy,
    QStyle,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from core import convert, global_shortcut, key_savings, page_status, tray_image
from ui import brand
from ui.components import (
    HotkeyEditorWidget,
    NoWheelComboBox,
)
from ui.convert_box import ConvertBox
from ui.toolkit_switch import toolkit_field
from ui.typography import mute, page_title

# Below this width the labels go above their fields.
NARROW_WIDTH = 620


class HintLabel(QLabel):
    """A hint that wraps when the page is too narrow for it, and is as tall as its lines."""

    def __init__(self, text):
        super().__init__(text)
        self.setWordWrap(True)

    # QFormLayout sizes a wrapping label for a guessed width, which left a blank line under short
    # hints; pin the height to the width the label really got.
    def resizeEvent(self, event):
        super().resizeEvent(event)
        # Pinning the height resizes the label again.
        if event.size().width() != event.oldSize().width():
            self._fit_height()

    def setText(self, text):
        if text == self.text():
            return
        super().setText(text)
        # The pinned height was for the old text, and a label that keeps its width gets no resize.
        self._fit_height()

    # A label takes the focus before its link does, which made the link two Tab presses away.
    def focusInEvent(self, event):
        super().focusInEvent(event)
        if event.reason() in (Qt.TabFocusReason, Qt.BacktabFocusReason):
            if self.textInteractionFlags() & Qt.LinksAccessibleByKeyboard:
                self.focusNextPrevChild(event.reason() == Qt.TabFocusReason)

    def _fit_height(self):
        # A pinned label measures no shorter than its pin.
        self.setMinimumHeight(0)
        self.setMaximumHeight(QWIDGETSIZE_MAX)
        height = self.heightForWidth(self.width())
        if height > 0:
            self.setFixedHeight(height)


def read_failed_line(text, failed):
    """A line telling why a change to a table does not save, shown until a reload reads it."""
    line = HintLabel(text)
    line.setObjectName("ReadFailedLine")
    line.searchable = False
    line.setVisible(failed)
    return line


def with_hint_below(widget, text):
    """Returns a widget holding the control and its hint, and the hint."""
    wrapper = QWidget()
    layout = QVBoxLayout(wrapper)
    layout.setContentsMargins(0, 0, 0, 0)
    layout.setSpacing(0)
    layout.addWidget(widget)
    hint = HintLabel(text)
    mute(hint)
    if isinstance(widget, QCheckBox):
        # Line the hint up with the checkbox text, not its box.
        style = widget.style()
        indent = style.pixelMetric(QStyle.PM_IndicatorWidth) + style.pixelMetric(
            QStyle.PM_CheckBoxLabelSpacing
        )
        hint.setContentsMargins(indent, 0, 0, 0)
    layout.addWidget(hint)
    return wrapper, hint


def with_hint_and_example(widget, key, shown, hint_text=None):
    """The control with its hint, the keys to try and the link to the rest, each when it has one."""
    if hint_text is None:
        hint_text = _(HINTS[key]) if key in HINTS else ""
    wrapper, hint = with_hint_below(widget, hint_text)
    hint.setVisible(bool(hint_text))
    if key in MORE:
        _offer_more(hint, hint_text, _(MORE[key]))
    if not shown:
        return wrapper, hint, None
    # In the font of the setting's name, so it is no larger than the setting it is under.
    example = QLabel(shown)
    example.setObjectName("SettingExample")
    example.setContentsMargins(hint.contentsMargins())
    wrapper.layout().addWidget(example)
    return wrapper, hint, example


def _offer_more(hint, short, more):
    """Ends a hint with a link that shows the rest of it in place."""
    plain = hint.textInteractionFlags()
    _end_with_link(hint, short, "more", _("Learn more"))
    hint.search_text = short
    hint.search_more = more

    def show_all(_link):
        hint.setTextFormat(Qt.PlainText)
        hint.setText(f"{short} {more}")
        # With no link left it is no longer a Tab stop.
        hint.setTextInteractionFlags(plain)

    hint.linkActivated.connect(show_all)


def _end_with_link(hint, text, target, name):
    lines = html.escape(text).replace("\n", "<br>")
    hint.setTextFormat(Qt.RichText)
    hint.setText(f'{lines} <a href="{target}">{html.escape(name)}</a>')
    hint.setTextInteractionFlags(Qt.LinksAccessibleByMouse | Qt.LinksAccessibleByKeyboard)


def _offer_guide(hint, short, model):
    """Ends the hint of the switch key with a link to the desktop shortcut guide, then to copy it.

    Returns what follows a change of the key while the guide is open.
    """
    shown = None

    def show():
        nonlocal shown
        shown = global_shortcut.guide(model)
        _end_with_link(hint, f"{short}\n{shown.text}\n{shown.command}", "copy", _("Copy"))

    def activated(link):
        if link == "more":
            show()
            return
        QGuiApplication.clipboard().setText(shown.command)
        # Said here: a message of the window would take the place of one with Undo.
        _end_with_link(hint, f"{short}\n{shown.text}\n{shown.command}", "copy", _("Copied"))

    _end_with_link(hint, short, "more", _("Learn more"))
    hint.search_text = short
    hint.search_more = global_shortcut.guide(model).text
    hint.linkActivated.connect(activated)

    def follow():
        if shown is not None and shown != global_shortcut.guide(model):
            show()

    return follow


class GroupHeader(QToolButton):
    """Opens and folds the rows of one group; the arrow shows which it does."""

    def __init__(self, title, size):
        super().__init__()
        self.setObjectName("GroupHeader")
        self.setCheckable(True)
        self.setAutoRaise(True)
        self.setCursor(Qt.PointingHandCursor)
        self.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.setText(f"{title} · {size}")
        self.setAccessibleName(title)
        font = self.font()
        font.setBold(True)
        self.setFont(font)
        self.toggled.connect(self._point)
        self._point(False)

    def _point(self, opened):
        self.setArrowType(Qt.DownArrow if opened else Qt.RightArrow)


class TipLine(QToolButton):
    """One typing tip on one line; the whole tip is in the tooltip and on the What's new page."""

    def __init__(self, text):
        super().__init__()
        self._text = text
        self.setObjectName("TipLine")
        self.setAutoRaise(True)
        self.setCursor(Qt.PointingHandCursor)
        self.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.setIcon(brand.theme_icon("dialog-information"))
        self.setToolTip(text)
        # As wide as the tip, left-aligned, and no wider than the page.
        self.setSizePolicy(QSizePolicy.Maximum, QSizePolicy.Fixed)
        font = self.font()
        font.setPointSizeF(font.pointSizeF() * 0.9)
        self.setFont(font)
        self.setText(text)

    def _padding(self):
        return self.iconSize().width() + 24

    def sizeHint(self):
        # From the whole tip, so the line grows back after the window was narrow.
        hint = super().sizeHint()
        return QSize(
            self.fontMetrics().horizontalAdvance(self._text) + self._padding(), hint.height()
        )

    def minimumSizeHint(self):
        return QSize(0, super().minimumSizeHint().height())

    def resizeEvent(self, event):
        super().resizeEvent(event)
        room = self.width() - self._padding()
        metrics = self.fontMetrics()
        # elidedText rounds differently from horizontalAdvance, so it can cut a tip that fits exactly.
        fits = metrics.horizontalAdvance(self._text) <= room
        self.setText(self._text if fits else metrics.elidedText(self._text, Qt.ElideRight, room))


class CardWidget(QFrame):
    """A visual container (Card) for grouping related settings."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setObjectName("SettingCard")

        self.main_layout = QVBoxLayout(self)
        self.main_layout.setContentsMargins(16, 16, 16, 16)
        self.main_layout.setSpacing(12)

        self.content_layout = QVBoxLayout()
        self.content_layout.setSpacing(10)
        self.main_layout.addLayout(self.content_layout)


class DynamicSettingsPage(QWidget):
    def __init__(
        self,
        dbus_handler: NgoSenDBusHandler,
        category: SettingsCategory = SettingsCategory.TYPING,
        parent=None,
        tip=None,
        on_tip=None,
        embedded=False,
        open_page=None,
    ):
        super().__init__(parent)
        self._open_page = open_page
        # An embedded page sits in another page's scroll area instead of its own.
        self._embedded = embedded
        self.dbus = dbus_handler
        self.category = category
        # A tip from the What's new page, shown above the form; clicking it opens that page.
        self._tip = tip
        self._on_tip = on_tip
        self.model = SettingsModel(dbus_handler)
        self.button_groups = []
        self._controls = {}
        self._fields = {}
        self._hidden_rows = []
        self._tray_image_shows = []
        self._custom_hint = None
        self._toggle_offer = None
        # Keeps an open desktop shortcut guide in step with the keys in use.
        self._follow_toggle_key = lambda: None
        self._retone_note = None
        self._running_line = None
        self._bian_note = None
        self._bian_button = None
        self._convert_box = None
        self._learned = None
        self._lifted_savings_note = None
        self._bian_note_lifted = False
        self._page_link_notes = {}
        self._following = False
        # Rows of each folded group by its header, and which groups the user opened.
        self._groups = {}
        self._wanted = {}
        self._opened = set()

        self._setup_ui()
        self.load_config()

    @property
    def current_values(self):
        return self.model.current

    @property
    def modified_values(self):
        return self.model.modified

    @property
    def all_metadata(self):
        return self.model.metadata

    @property
    def controls(self):
        return self._controls

    def value_of(self, key):
        return self.model.value_of(key)

    def showEvent(self, event):
        """Force layout refresh when page becomes visible to fix initialization overflow."""
        super().showEvent(event)
        # A page sized while hidden measured a scroll area that had not been laid out yet.
        QTimer.singleShot(0, self._measure_shown_page)
        # Text typed in this window since, such as in Try it, is learned too.
        if self._learned is not None:
            self._show_learned()

    def _setup_ui(self):
        self.layout = QVBoxLayout(self)
        self.layout.setContentsMargins(0, 0, 0, 0)

        self.container = QWidget()
        self.container_layout = QVBoxLayout(self.container)
        self.container_layout.setSpacing(20)
        if self._embedded:
            self.container_layout.setContentsMargins(0, 0, 0, 0)
            self.layout.addWidget(self.container)
            return
        self.container_layout.setContentsMargins(30, 20, 30, 20)
        self.scroll = QScrollArea()
        self.scroll.setWidgetResizable(True)
        self.scroll.setFrameShape(QFrame.NoFrame)
        self.scroll.setWidget(self.container)
        self.layout.addWidget(self.scroll)

    def _scroll_area(self):
        if not self._embedded:
            return self.scroll
        parent = self.parentWidget()
        while parent and not isinstance(parent, QScrollArea):
            parent = parent.parentWidget()
        return parent

    def load_config(self, values=None):
        """Shows the saved settings, or `values` as unsaved changes on top of them.

        Returns whether the page was drawn again.
        """
        self.blockSignals(True)
        try:
            # Without fcitx5 the window already says it cannot be reached. Without metadata there
            # is nothing to draw.
            loaded = self.model.load(values) and bool(self.all_metadata)
            # Controls drawn before stay, since a page without them breaks on the next resize.
            if not loaded and self.container_layout.count():
                return False
            while self.container_layout.count():
                item = self.container_layout.takeAt(0)
                if item.widget():
                    item.widget().deleteLater()
            # A reload that fails leaves no form; a resize or show must not reach the deleted one.
            self.form = None
            self.button_groups.clear()
            self._controls.clear()
            self._fields.clear()
            self._hidden_rows = []
            self._groups = {}
            self._wanted = {}
            self._tray_image_shows = []
            self._custom_hint = None
            self._toggle_offer = None
            self._follow_toggle_key = lambda: None
            self._retone_note = None
            self._running_line = None
            if not self._bian_note_lifted:
                self._bian_note = None
            self._bian_button = None
            self._savings_note = None
            self._short_typing_note = None
            self._saving_hints = {}
            self._examples = {}
            self._method_hints = {}
            self._convert_box = None
            self._learned = None
            self._mode_hint = None
            self._mode_buttons = {}
            self._tray_preview = None
            if not loaded:
                return False

            if not self.property("inTab") and not self._embedded:
                title = PAGE_TITLES.get(self.category, self.category.name.capitalize())
                self.container_layout.addWidget(page_title(_(title)))
                if self.category in PAGE_LINES:
                    line = mute(HintLabel(_(PAGE_LINES[self.category])))
                    # About the page, not a setting.
                    line.searchable = False
                    self.container_layout.addWidget(line)
            if self.category == SettingsCategory.TYPING:
                self._render_running_line()
            if self._tip:
                line = TipLine(_("Tip: {}").format(_(self._tip["text"])))
                if self._on_tip:
                    line.clicked.connect(self._on_tip)
                # In a widget of its own, so a reload removes the button with it.
                holder = QWidget()
                row = QHBoxLayout(holder)
                row.setContentsMargins(0, 0, 0, 0)
                row.addWidget(line)
                row.addStretch()
                self.container_layout.addWidget(holder)
            if LEARNING_GROUP in SETTINGS_MAP.get(self.category, {}):
                self._table_note = HintLabel(
                    _("The guessing table is not installed, so Đoán dấu cannot add marks yet.")
                )
                self._table_note.searchable = False
                self._table_note.hide()
                self.container_layout.addWidget(self._table_note)
            if self.category == SettingsCategory.QUICK:
                self._savings_note = self._lifted_savings_note or HintLabel("")
                self._savings_note.setObjectName("SavingsNote")
                self._savings_note.searchable = False
                if self._lifted_savings_note is None:
                    self.container_layout.addWidget(self._savings_note)
            older = page_status.older_fcitx_line(self.model, self.category)
            if older:
                note = HintLabel(older)
                note.setObjectName("OlderFcitxNote")
                note.searchable = False
                self.container_layout.addWidget(note)
            if self.category != SettingsCategory.BIAN:
                self._render_bian_note()

            form_widget = QWidget()
            self.form = QFormLayout(form_widget)
            self.form.setLabelAlignment(Qt.AlignRight | Qt.AlignVCenter)
            self.form.setFieldGrowthPolicy(QFormLayout.AllNonFixedFieldsGrow)
            self._update_wrap_policy()
            self.container_layout.addWidget(form_widget)

            for index, (group, keys) in enumerate(SETTINGS_MAP.get(self.category, {}).items()):
                shown = [k for k in keys if k in self.all_metadata]
                if group == MENU_GROUP and not shown:
                    continue
                if index:
                    self.form.addRow(self._separator())
                folded = starts_folded(self.category, group)
                group_label = _(group) + ":"
                name_line = None
                links = WEB_LINKS.get(group, [])
                if folded:
                    size = len(shown) + len(PAGE_LINKS.get(group, []))
                    header = GroupHeader(_(group), group_size(size))
                    # Found by the group's name, it leads to the first setting, as the label did.
                    header.search_text = _(group)
                    self.form.addRow(header)
                    first_row = self.form.rowCount()
                    # The header names the group.
                    group_label = ""
                elif group == OTHER_GROUP and shown:
                    name_line = self._heading(_(group))
                    self.form.addRow(name_line)
                    group_label = None
                elif group in GROUPS_WITH_NAME_LINE and (shown or links):
                    name_line = QLabel(group_label)
                    beside = QWidget()
                    if group == SHORT_TYPING_GROUP:
                        beside = self._short_typing_note = mute(HintLabel(""))
                        beside.searchable = False
                    elif group in GROUP_LINES:
                        beside = mute(HintLabel(_(GROUP_LINES[group])))
                        beside.searchable = False
                    self.form.addRow(name_line, beside)
                    group_label = ""
                for k in keys:
                    item = self.all_metadata.get(k)
                    if not item:
                        continue
                    if k == "ToggleKey":
                        self._render_toggle_key(item)
                    elif k == "SettingsToolkit":
                        self._render_toolkit(item)
                    elif item[1] in ("List|Key", "Hotkey"):
                        self._render_hotkey(item)
                    elif k == "Mode":
                        self._render_mode_buttons(item)
                    elif k in TRAY_IMAGE_KEYS:
                        self._render_tray_image(item)
                    elif k in ON_OFF_ENUMS:
                        self._render_on_off(item, group_label)
                        group_label = ""
                    elif "Enum" in item[4] or k in CHOICE_NAMES:
                        self._render_combobox(item)
                    elif item[1] == "Boolean":
                        self._render_checkbox(item, group_label)
                        group_label = ""
                if name_line and shown:
                    # Search opens the group at its first setting.
                    name_line.setBuddy(self._controls.get(shown[0]))
                for link in links:
                    self._render_web_link(*link)
                for page, label, hint in PAGE_LINKS.get(group, []):
                    self._render_page_link(page, label, hint)
                if group == LOOK_GROUP:
                    self._render_tray_preview()
                if group == CONVERT_CHARSETS:
                    self._render_swap()
                if group == LEARNING_GROUP:
                    self._render_learned_link()
                if folded:
                    self._fold(header, group, first_row)

            if self.category == SettingsCategory.TYPING:
                self.form.addRow(self._separator())
                self._render_try_it()
            if self.category == SettingsCategory.CONVERT:
                self.form.addRow(self._separator())
                self._convert_box = ConvertBox(self.model, self.dbus)
                self.form.addRow(_("Convert here:"), self._convert_box)

            if self.category == SettingsCategory.BIAN:
                self._render_bian_note()

            self._apply_locks()
            # Measured again once the new rows are shown, which Qt does on the next event loop pass.
            QTimer.singleShot(0, self._update_wrap_policy)
            self.refresh_status()
            self.container_layout.addStretch()
            # The new controls joined the end of the Tab order, after the window's bottom buttons.
            getattr(self.window(), "keep_bottom_bar_last", lambda: None)()
            return True
        finally:
            self.blockSignals(False)

    def _heading(self, text):
        """A group name in line with the names of the folded groups."""
        heading = QLabel(text)
        font = heading.font()
        font.setBold(True)
        heading.setFont(font)
        heading.setContentsMargins(self._heading_indent(), 0, 0, 0)
        return heading

    def _heading_indent(self):
        # The folded groups have an arrow before the name.
        return self.style().pixelMetric(QStyle.PM_SmallIconSize) + 4

    def _render_page_link(self, page, label, hint):
        if self._open_page is None and page != "learned":
            return
        field = QWidget()
        layout = QVBoxLayout(field)
        layout.setContentsMargins(0, 0, 0, 0)
        button = QPushButton(_(label))
        button.page_name = page
        button.clicked.connect(
            lambda _c=False, page=page: self._open_page and self._open_page(page)
        )
        layout.addWidget(button, 0, Qt.AlignLeft)
        note = mute(HintLabel(_(hint) if hint else ""))
        # The page it opens is searched on its own.
        note.searchable = False
        layout.addWidget(note)
        self._page_link_notes[page] = note
        self.form.addRow("", field)

    def _render_web_link(self, label, hint, place):
        button = QPushButton(QIcon.fromTheme("internet-services"), _(label))
        button.clicked.connect(
            lambda: QDesktopServices.openUrl(
                QUrl(bian_url(place, self.model.value_of("BiAnLevel")))
            )
        )
        field = with_hint_below(button, _(hint))[0] if hint else button
        button.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        button.search_text = _(label).rstrip("…")
        self.form.addRow("", field)

    def _render_bian_note(self):
        """What BiAn does not use on this page, or on its own page what it needs."""
        if not self._bian_note_lifted:
            self.container_layout.addWidget(self._new_bian_note())
        self._show_bian_note(self.model)

    def _new_bian_note(self):
        self._bian_note = HintLabel("")
        self._bian_note.setObjectName("BianNote")
        self._bian_note.searchable = False
        self._bian_note.hide()
        return self._bian_note

    def _show_bian_note(self, model):
        if self._bian_note is None:
            return
        own = self.category == SettingsCategory.BIAN
        text = page_status.bian_notes(model) if own else page_status.bian_line(model, self.category)
        self._bian_note.setText(text)
        self._bian_note.setVisible(bool(text))

    def _render_learned_link(self):
        # Not in DEPENDS: what was learned can be seen and forgotten with guessing off.
        self._render_page_link("learned", LEARNED_LINK, "")
        self._learned_line = self._page_link_notes["learned"]
        self._learned = Learned(self.dbus)
        self._corrections = Corrections(self.dbus)

    def _form_labels(self):
        items = (
            self.form.itemAt(row, QFormLayout.LabelRole) for row in range(self.form.rowCount())
        )
        return [item.widget() for item in items if item and isinstance(item.widget(), QLabel)]

    def _pin_label_column(self, pinned):
        # Sized for every label, hidden ones too, so turning a switch on does not move it sideways.
        # Labels above their fields are left as they are.
        labels = self._form_labels()
        width = max((label.sizeHint().width() for label in labels), default=0) if pinned else 0
        side = self.form.labelAlignment() if pinned else Qt.AlignLeft
        for label in labels:
            label.setMinimumWidth(width)
            # A label as wide as its column no longer gets placed by the form.
            vertical = label.alignment() & Qt.AlignVertical_Mask
            label.setAlignment(vertical | (side & Qt.AlignHorizontal_Mask))

    def _fold(self, header, group, first_row):
        rows = []
        for row in range(first_row, self.form.rowCount()):
            label = self.form.itemAt(row, QFormLayout.LabelRole)
            field = self.form.itemAt(row, QFormLayout.FieldRole) or self.form.itemAt(
                row, QFormLayout.SpanningRole
            )
            if field and field.widget():
                rows.append((label.widget() if label else None, field.widget()))
        self._groups[header] = rows
        keys = SETTINGS_MAP[self.category][group]
        header.setting_key = next((key for key in keys if self.control_for(key)), None)
        header.setChecked(group in self._opened)
        header.toggled.connect(lambda opened: self._open_group(header, group, opened))
        self._open_group(header, group, header.isChecked())

    def _open_group(self, header, group, opened):
        (self._opened.add if opened else self._opened.discard)(group)
        for label, field in self._groups[header]:
            shown = opened and self._wanted.get(field, True)
            field.setVisible(shown)
            if label:
                label.setVisible(shown)
        self._update_wrap_policy()

    def _folded(self, field):
        return any(
            not header.isChecked() and any(field is f for _l, f in rows)
            for header, rows in self._groups.items()
        )

    def open_group_of(self, widget):
        """Opens the folded group holding a widget, so the window can scroll to it."""
        for header, rows in self._groups.items():
            if header is widget or any(
                field is widget or field.isAncestorOf(widget) for _l, field in rows
            ):
                header.setChecked(True)
                self.container_layout.activate()

    def _show_row(self, field, visible):
        """Shows or hides a form row with its label; the form closes up the space either way."""
        self._wanted[field] = visible
        visible = visible and not self._folded(field)
        field.setVisible(visible)
        label = self.form.labelForField(field)
        if label:
            label.setVisible(visible)
        if field not in self._hidden_rows:
            self._hidden_rows.append(field)

    def _side_by_side_needs(self):
        labels = self._form_labels()
        label_width = max((label.sizeHint().width() for label in labels), default=0)
        # Side by side, the label column is pinned wide enough for hidden labels too, which a
        # rebuilt form has not done yet.
        in_use = max(
            (lb.minimumSizeHint().width() for lb in labels if not lb.isHidden()), default=0
        )
        width = self.container.minimumSizeHint().width() + max(0, label_width - in_use)
        # Rows a switch or a folded group can bring back count too, or showing them could
        # overflow the window.
        folded = [field for rows in self._groups.values() for _label, field in rows]
        hidden = [field for field in self._hidden_rows + folded if field.isHidden()]
        if not hidden:
            return width

        def needs(field):
            # A field-only row still sits in the field column, right of the labels.
            in_column = self.form.getWidgetPosition(field)[1] == QFormLayout.FieldRole
            return field.minimumSizeHint().width() + (label_width if in_column else 0)

        rows = (
            self.form.itemAt(row, role)
            for row in range(self.form.rowCount())
            for role in (QFormLayout.FieldRole, QFormLayout.SpanningRole)
        )
        shown = [
            item.widget()
            for item in rows
            if item and item.widget() and not item.widget().isHidden()
        ]
        widest_shown = max((needs(field) for field in shown), default=0)
        return width + max(0, max(needs(field) for field in hidden) - widest_shown)

    def control_for(self, key):
        """The widget that edits a setting, for the window to scroll to and focus."""
        return self._controls.get(key)

    def is_modified_from_default(self):
        return self.model.is_modified_from_default()

    def is_modified(self):
        return self.model.is_modified()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self._update_wrap_policy()

    def _measure_shown_page(self):
        self._update_wrap_policy()
        if self.form is not None:
            # Otherwise the new policy shows only on the next layout pass, after the first paint.
            self.form.activate()

    def _update_wrap_policy(self):
        if getattr(self, "form", None) is None:
            return
        # Measured side by side only, since labels above fields need less width.
        if self.form.rowWrapPolicy() == QFormLayout.DontWrapRows:
            self._side_by_side_width = self._side_by_side_needs()
        scroll = self._scroll_area()
        if scroll is None:
            return
        room = scroll.viewport().width()
        if not scroll.verticalScrollBar().isVisible():
            # A row a switch brings back can make the page scroll, and the scroll bar takes room.
            room -= self.style().pixelMetric(QStyle.PM_ScrollBarExtent)
        too_wide = room < getattr(self, "_side_by_side_width", 0)
        narrow = self.width() < NARROW_WIDTH or too_wide
        self.form.setRowWrapPolicy(QFormLayout.WrapAllRows if narrow else QFormLayout.DontWrapRows)
        self._pin_label_column(not narrow)

    @staticmethod
    def _separator():
        line = QFrame()
        line.setFrameShape(QFrame.HLine)
        line.setFrameShadow(QFrame.Sunken)
        return line

    def _with_hint(self, widget, key):
        hint_text = page_status.hint(self.model, key)
        self._fields[key] = widget
        shown = page_status.example(self.model, key)
        if not hint_text and not shown:
            return widget
        wrapper, hint, example = with_hint_and_example(widget, key, shown, hint_text)
        layout = wrapper.layout()
        if example is not None:
            self._examples[key] = example
        changes = key in VNI_HINTS or key == "ShowModeTeencode"
        if key in VALUE_HINTS or (changes and key not in key_savings.KEYS):
            self._method_hints[key] = hint
        if key in key_savings.KEYS:
            self._saving_hints[key] = hint
        if key == "RetoneSelection":
            self._retone_note = HintLabel("")
            self._retone_note.setContentsMargins(hint.contentsMargins())
            self._retone_note.setObjectName("RetoneNote")
            self._retone_note.searchable = False
            mute(self._retone_note)
            self._retone_note.hide()
            layout.addWidget(self._retone_note)
        self._fields[key] = wrapper
        return wrapper

    def _render_running_line(self):
        line = self._running_line = HintLabel(page_status.running_line(self.model))
        line.setObjectName("RunningLine")
        line.searchable = False
        link = HintLabel(f'<a href="check">{html.escape(_("Typing goes wrong in an app?"))}</a>')
        link.setObjectName("CheckLink")
        link.searchable = False
        link.linkActivated.connect(
            lambda _url: getattr(self.window(), "show_page", lambda _name: None)("check")
        )
        # In a widget, so a reload deletes the labels with it.
        box = QWidget()
        row = QVBoxLayout(box)
        row.setContentsMargins(0, 0, 0, 0)
        row.setSpacing(2)
        row.addWidget(line)
        row.addWidget(link)
        self.container_layout.addWidget(box)

    def _render_try_it(self):
        try_it = QLineEdit()
        try_it.setPlaceholderText(_("Type here to test"))
        try_it.setFont(brand.sized_font(17))
        self.form.addRow(_("Try it:"), try_it)

    def _show_learned(self):
        status = self._learned.status()
        entries, why = self._corrections.entries()
        self._learned_line.setText(f"{status.line} {why or corrections_line(entries)}")
        self._table_note.setVisible(status.table_missing)

    def _page_message(self, text, error=False):
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, error=error)

    def refresh_status(self):
        """Shows the notes that depend on what fcitx5 holds, without rebuilding the page."""
        if self._learned is not None:
            self._show_learned()
        # A switch can be turned on from another window while this one is open, and the
        # settings it shows or hides have to follow.
        follows = any(key in self._controls for key in (*DEPENDS, "ModeMenuKey", "ToggleScope"))
        # So can automatic capitals, from fcitx5's own config window.
        capitals = ("AutoCapitalizeAfterPunctuation", "CapitalizeStartOfText")
        follows = follows or any(key in self._controls for key in capitals)
        notes = (self._custom_hint, self._retone_note, self._running_line, self._bian_note)
        if all(note is None for note in notes) and not follows:
            return
        model = page_status.read(self.dbus)
        # What fcitx5 uses, so a change not saved yet, or refused, is not reported as running.
        running = page_status.running_line(model)
        if model is not None:
            if self.model.modified:
                model.current.update(self.model.modified)
            else:
                self.model.follow(model)
                self._show_values()
        if self._running_line is not None:
            self._running_line.setText(running)
        self._show_savings()
        self._show_bian_note(model)
        for label, line in (
            (self._custom_hint, lambda: page_status.custom_without_keys_line(model, self.dbus)),
            (self._retone_note, lambda: page_status.retone_line(model)),
        ):
            if label is not None:
                text = line() if model is not None else ""
                label.setText(text)
                label.setVisible(bool(text))

    def lift_savings_note(self):
        """Hands the line to a page that shows these settings below its own; a reload keeps it."""
        if self._lifted_savings_note is None:
            # Made even when the settings could not be read, for when they can.
            self._lifted_savings_note = self._savings_note or HintLabel("")
            self._lifted_savings_note.setVisible(self._savings_note is not None)
        return self._lifted_savings_note

    def lift_bian_note(self):
        """Hands over the note about BiAn, as it is about the page's own settings too."""
        self._bian_note_lifted = True
        return self._bian_note or self._new_bian_note()

    def _show_savings(self):
        for key, hint in self._method_hints.items():
            hint.setText(page_status.hint(self.model, key))
        for key, example in self._examples.items():
            example.setText(page_status.example(self.model, key))
        if self._savings_note is None:
            return
        line = page_status.savings_line(self.model)
        self._savings_note.setText(line)
        self._savings_note.setVisible(bool(line))
        if self._short_typing_note is not None:
            self._short_typing_note.setText(page_status.short_typing_line(self.model))
        for key, hint in self._saving_hints.items():
            hint.setText(page_status.hint_with_saving(self.model, key))

    def _show_values(self):
        """Moves the controls to the model's values, as nothing the user changed."""
        self._following = True
        for key, control in self._controls.items():
            value = self.model.value_of(key)
            if key == "InputMethod" and value in RETIRED_INPUT_METHODS:
                if control.findData(value) < 0:
                    control.setSizeAdjustPolicy(QComboBox.AdjustToContents)
                    control.addItem(_(value), value)
            if key in ON_OFF_ENUMS:
                control.setChecked(value != ON_OFF_ENUMS[key][1])
                control.setText(on_off_label(key, value))
            elif isinstance(control, HotkeyEditorWidget):
                control.follow_key(self.model.shown_hotkey(key))
            elif isinstance(control, QCheckBox):
                control.setChecked(str(value).lower() == "true")
            elif isinstance(control, QComboBox) and control.findData(str(value)) >= 0:
                control.setCurrentIndex(control.findData(str(value)))
        if self._toggle_offer is not None:
            self._toggle_offer.setVisible(not self.model.toggle_is_ctrl_shift())
        self._follow_toggle_key()
        self._show_mode()
        for show in self._tray_image_shows:
            show()
        self._update_tray_preview()
        self._following = False
        self._apply_locks()

    def _apply_locks(self):
        for key in DEPENDS:
            if key not in self._controls:
                continue
            field = self._fields.get(key, self._controls[key])
            self._show_row(field, self.model.locked_by(key) is None)

    def _render_hotkey(self, item):
        key, type_str, label, default, annotations = item
        val = self.current_values.get(key, default)
        hotkey_str = val.get("0", "") if isinstance(val, dict) else ""

        hk_btn = HotkeyEditorWidget(hotkey_str)
        hk_btn.setFixedWidth(235)
        self._controls[key] = hk_btn
        hk_btn.textChanged.connect(lambda text, k=key: self._set_first_hotkey(k, text))
        self.form.addRow(_(label) + ":", self._with_hint(hk_btn, key))

    def _render_toggle_key(self, item):
        key, type_str, label, default, annotations = item
        model = self.model

        editor = HotkeyEditorWidget(model.shown_toggle_key(key))
        editor.setFixedWidth(235)
        self._controls[key] = editor
        field = QWidget()
        layout = QVBoxLayout(field)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        layout.addWidget(editor)
        hint = HintLabel(_(HINTS[key]))
        mute(hint)
        has_guide = global_shortcut.guide(model) is not None
        follow_key = _offer_guide(hint, _(HINTS[key]), model) if has_guide else lambda: None
        self._follow_toggle_key = follow_key
        layout.addWidget(hint)

        # Upgrades kept Ctrl+Space; UniKey's key is one click away.
        offer = self._toggle_offer = QWidget()
        offer_layout = QHBoxLayout(offer)
        offer_layout.setContentsMargins(0, 4, 0, 0)
        offer_text = QLabel(_("Switch with Ctrl+Shift, as in UniKey?"))
        # Hidden once Ctrl+Shift is in use; the key's own label is the one to find.
        offer_text.searchable = False
        use_ctrl_shift = QPushButton(_("Use Ctrl+Shift"))
        offer_layout.addWidget(offer_text)
        offer_layout.addWidget(use_ctrl_shift)
        offer_layout.addStretch(1)
        # Placed first: a widget shown before it has a parent opens as a window of its own.
        layout.addWidget(offer)
        offer.setVisible(not model.toggle_is_ctrl_shift(key))

        def choose_ctrl_shift():
            model.use_ctrl_shift(key)
            self.update_config(key, model.current[key])
            editor.set_key(model.shown_toggle_key(key))
            offer.setVisible(False)
            follow_key()

        def changed(text):
            model.set_toggle_key(text, key)
            self.update_config(key, model.current[key])
            if model.toggle_is_ctrl_shift(key):
                editor.set_key(model.shown_toggle_key(key))
            offer.setVisible(not model.toggle_is_ctrl_shift(key))
            follow_key()

        editor.textChanged.connect(changed)
        use_ctrl_shift.clicked.connect(choose_ctrl_shift)

        others = [n for n in (self.dbus.input_method_names() or []) if n != "ngosen"]
        if others:
            hint = HintLabel(
                _("fcitx5 has other input methods too; its own key still switches to them.")
            )
            mute(hint)
            layout.addWidget(hint)
        self.form.addRow(_(label) + ":", field)

    def _set_first_hotkey(self, key, text):
        self.model.set_first_hotkey(key, text)
        # Clearing the first key leaves the next one in use.
        self._controls[key].follow_key(self.model.shown_hotkey(key))
        self.update_config(key, self.model.current[key])

    def _render_swap(self):
        if not {"ConvertFrom", "ConvertTo"} <= self._controls.keys():
            return
        button = QPushButton(QIcon.fromTheme("object-flip-vertical"), _("S&wap"))
        button.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)

        def swap():
            source, target = self._controls["ConvertFrom"], self._controls["ConvertTo"]
            first, second = source.currentIndex(), target.currentIndex()
            source.setCurrentIndex(second)
            target.setCurrentIndex(first)

        button.clicked.connect(swap)
        self.form.addRow("", button)

    def _render_toolkit(self, item):
        field, button = toolkit_field(self.model)
        self._controls[item[0]] = button
        self.form.addRow(_(item[2]) + ":", self._with_hint(field, item[0]))

    def _render_combobox(self, item):
        key, type_str, label, default, annotations = item
        val = str(self.current_values.get(key, default))

        combo = NoWheelComboBox()
        combo.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        self._controls[key] = combo
        for rb_text in offered_values(key, annotations.get("Enum", {}), val):
            combo.addItem(choice_name(key, rb_text), rb_text)

        idx = combo.findData(val)
        if idx >= 0:
            combo.setCurrentIndex(idx)

        combo.currentIndexChanged.connect(
            lambda _index, k=key: self.update_config(k, combo.currentData())
        )
        field = self._with_example(combo) if key == "InputMethod" else combo
        self.form.addRow(_(label) + ":", self._with_hint(field, key))

    def _with_example(self, combo):
        wrapper = QWidget()
        layout = QVBoxLayout(wrapper)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(4)
        layout.addWidget(combo)
        example = QLabel()
        example.setObjectName("TypingExample")
        example.setFont(brand.sized_font(16))
        layout.addWidget(example)
        self._bian_button = QPushButton(_("Open the BiAn page"))
        self._bian_button.page_name = "bian"
        self._bian_button.clicked.connect(lambda: self._open_page and self._open_page("bian"))
        layout.addWidget(self._bian_button, 0, Qt.AlignLeft)
        # Custom takes its keys only from the Keymap tab, so without one it types no marks.
        self._custom_hint = HintLabel("")
        self._custom_hint.setObjectName("CustomKeymapHint")
        self._custom_hint.searchable = False
        mute(self._custom_hint)
        self._custom_hint.hide()
        layout.addWidget(self._custom_hint)

        def show_example():
            text = TYPING_EXAMPLES.get(combo.currentData(), "")
            example.setText(text)
            example.setVisible(bool(text))
            self._bian_button.setVisible(combo.currentData() == "BiAn")

        combo.currentIndexChanged.connect(lambda _index: show_example())
        show_example()
        return wrapper

    def _render_mode_buttons(self, item):
        key, type_str, label, default, annotations = item
        row = QWidget()
        row.setObjectName("ModeButtons")
        row.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Fixed)
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        group = QButtonGroup(row)
        modes = set(annotations.get("Enum", {}).values())
        for mode in MODE_BUTTON_ORDER:
            if mode not in modes:
                continue
            button = QPushButton(_(mode))
            button.setCheckable(True)
            button.clicked.connect(lambda _checked=False, m=mode: self.update_config(key, m))
            group.addButton(button)
            layout.addWidget(button)
            self._mode_buttons[mode] = button
        brand.follow_theme(row, self._style_mode_buttons, source=self)
        self.button_groups.append(group)
        wrapper, self._mode_hint = with_hint_below(row, "")
        # It changes with the mode, so search would find it only some of the time.
        self._mode_hint.searchable = False
        wrapper.setting_key = key
        self._fields[key] = wrapper
        self._show_mode()
        self.form.addRow(_(label) + ":", wrapper)

    def _show_mode(self):
        if self._mode_hint is None:
            return
        mode = shown_mode(str(self.model.value_of("Mode")))
        if mode in self._mode_buttons:
            self._mode_buttons[mode].setChecked(True)
        self._mode_hint.setText(_(MODE_HINTS[mode]) if mode in MODE_HINTS else "")

    def _style_mode_buttons(self, row):
        enamel = brand.pick(self, brand.ENAMEL)
        row.setStyleSheet(
            f"QWidget#ModeButtons QPushButton:checked {{ background: {enamel};"
            f" color: {brand.ON_ENAMEL}; border: 1px solid {enamel}; border-radius: 4px;"
            " padding: 4px 12px; }"
        )

    def _render_checkbox(self, item, group_label):
        key, type_str, label, default, annotations = item
        val = self.current_values.get(key, default)

        cb = QCheckBox(_(label))
        self._controls[key] = cb
        cb.setChecked(str(val).lower() == "true")
        cb.toggled.connect(
            lambda checked, k=key: self.update_config(k, "True" if checked else "False")
        )
        field = self._with_hint(cb, key)
        if group_label is None:
            # Under a heading: the label column comes and goes with the groups above.
            field.setContentsMargins(self._heading_indent(), 0, 0, 0)
            self.form.addRow(field)
        else:
            self.form.addRow(group_label, field)

    def _render_on_off(self, item, group_label):
        key, _kind, _label, default, _annotations = item
        value = self.current_values.get(key, default)
        cb = QCheckBox(on_off_label(key, value))
        self._controls[key] = cb
        cb.setChecked(value != ON_OFF_ENUMS[key][1])
        cb.toggled.connect(lambda checked, k=key: self._toggle_on_off(k, checked))
        self.form.addRow(group_label, self._with_hint(cb, key))

    def _toggle_on_off(self, key, checked):
        on, off = ON_OFF_ENUMS[key]
        self.update_config(key, on if checked else off)
        self._controls[key].setText(on_off_label(key, on if checked else off))

    def _tray_icon_names(self):
        return self.model.tray_icons(brand.is_dark(self))

    def _render_tray_preview(self):
        preview = QLabel()
        preview.setObjectName("TrayIconPreview")
        preview.setAccessibleName(_("Tray icons for Vietnamese and English"))
        caption = HintLabel(_("Vietnamese, English"))
        mute(caption)
        row = QWidget()
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(8)
        layout.addWidget(preview)
        layout.addWidget(caption)
        layout.addStretch()
        self._tray_preview = preview
        brand.follow_theme(preview, lambda _w: self._update_tray_preview())
        self.form.addRow(_("In the tray:"), row)

    def _update_tray_preview(self):
        preview = getattr(self, "_tray_preview", None)
        if preview is None:
            return
        names, dark = self._tray_icon_names()
        preview.setPixmap(brand.tray_preview(names, dark))

    def _render_tray_image(self, item):
        key, _type, label, _default, _annotations = item
        row = QWidget()
        layout = QHBoxLayout(row)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(8)
        pick = QPushButton(_("Choose…"))
        clear = QPushButton(_("Remove"))
        for button, name in zip((pick, clear), TRAY_IMAGE_BUTTONS[key]):
            button.setAccessibleName(_(name))
        shown = QLabel()
        shown.setObjectName("TrayImage")
        for widget in (pick, clear, shown):
            layout.addWidget(widget)
        layout.addStretch()
        self._controls[key] = pick

        def show():
            path = str(self.model.value_of(key) or "")
            if path:
                shown.setPixmap(QIcon(path).pixmap(22, 22))
            else:
                shown.setText(_("Default"))
            clear.setEnabled(bool(path))

        def choose():
            path, _filter = QFileDialog.getOpenFileName(
                self, _(label), os.path.expanduser("~"), _("Images (*.svg *.png)")
            )
            if path:
                self.use_tray_image(key, path)

        pick.clicked.connect(choose)
        clear.clicked.connect(lambda: self.update_config(key, ""))
        self._tray_image_shows.append(show)
        show()
        self.form.addRow(_(label) + ":", self._with_hint(row, key))

    def use_tray_image(self, key, path):
        """Copies the picked image where trays find it and points the setting at the copy."""
        try:
            saved = str(self.model.saved.get(key, ""))
            copy = tray_image.install(path, TRAY_IMAGE_KEYS[key], keep={saved})
        except (OSError, ValueError) as e:
            QMessageBox.warning(self, _("Tray icon"), _("Could not use this image: {}").format(e))
            return
        self.update_config(key, copy)

    def load_data(self):
        """Standardized reload method (alias for load_config)."""
        self.load_config()

    def restore_defaults(self):
        """Resets current values to engine defaults."""
        self.blockSignals(True)
        try:
            defaults = self.model.reset_values()
            if defaults is not None:
                self.load_config(values=defaults)
        finally:
            self.blockSignals(False)

    def save_data(self) -> bool:
        """Commits all staged changes to DBus."""
        return self.model.save()

    def change_label(self):
        return self.model.label(getattr(self, "_last_changed_key", None))

    def update_config(self, key: str, new_value):
        """Updates internal state and notifies parent window of change."""
        if self._following:
            return
        self.model.set(key, new_value)
        self._last_changed_key = key
        self._apply_locks()
        if key == "Mode":
            self._show_mode()
        if key in ("InputMethod", "OutputCharset", "RetoneSelection"):
            self.refresh_status()
        if key in key_savings.KEYS or key in VALUE_HINTS:
            self._show_savings()
        if key in TRAY_KEYS:
            self._update_tray_preview()
            for show in self._tray_image_shows:
                show()
        if key in convert.SETTING_KEYS and self._convert_box is not None:
            self._convert_box.refresh()

        # Notify the parent window (NgoSenSettingsWindow) if it exists
        main_win = self.window()
        if hasattr(main_win, "on_changed"):
            main_win.on_changed()
