# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The one message over the bottom of the pages: what was saved, or what went wrong."""

from i18n import _
from qtpy.QtCore import QEvent, QPoint, QSize, Qt, QTimer, Signal
from qtpy.QtGui import QIcon, QPainter
from qtpy.QtWidgets import (
    QApplication,
    QFrame,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QScrollArea,
    QToolButton,
)

from ui import brand

SHOWN_MS = 5000
SIDE_MARGIN = 20
GAP = 8


class MessageLabel(QLabel):
    """Cuts a long line short, keeping both ends of a path; a wrapping label shows all of it."""

    def minimumSizeHint(self):
        hint = super().minimumSizeHint()
        return hint if self.wordWrap() else QSize(0, hint.height())

    def paintEvent(self, event):
        if self.wordWrap():
            super().paintEvent(event)
            return
        text = self.fontMetrics().elidedText(self.text(), Qt.ElideMiddle, self.width())
        QPainter(self).drawText(self.rect(), Qt.AlignLeft | Qt.AlignVCenter, text)


class MessageBar(QFrame):
    """Floats over `host` instead of taking room in a layout, so showing it moves no control."""

    gone = Signal()

    def __init__(self, host, on_undo):
        super().__init__(host.parentWidget())
        self.host = host
        self.setObjectName("SaveMessage")
        layout = QHBoxLayout(self)
        layout.setContentsMargins(12, 6, 6, 6)
        self.label = MessageLabel()
        # Messages quote what users typed, such as a macro key `<br>`.
        self.label.setTextFormat(Qt.PlainText)
        layout.addWidget(self.label, 1)
        self.action_button = QPushButton()
        self.action_button.clicked.connect(lambda: self._action and self._action())
        self._action = None
        layout.addWidget(self.action_button)
        self.undo_button = QPushButton(_("&Undo"))
        self.undo_button.clicked.connect(on_undo)
        layout.addWidget(self.undo_button)
        self.close_button = QToolButton()
        self.close_button.setAutoRaise(True)
        self.close_button.setToolTip(_("Close"))
        self.close_button.setAccessibleName(_("Close"))
        icon = QIcon.fromTheme("window-close")
        if icon.isNull():
            self.close_button.setText("×")
        else:
            self.close_button.setIcon(icon)
        self.close_button.clicked.connect(self.dismiss)
        layout.addWidget(self.close_button)
        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.setInterval(SHOWN_MS)
        self.timer.timeout.connect(self._expire)
        # A wrapped label above the control can settle its height only after the first scroll.
        self.recheck = QTimer(self)
        self.recheck.setSingleShot(True)
        self.recheck.setInterval(0)
        self.recheck.timeout.connect(self._keep_focus_clear)
        self.hide()
        host.installEventFilter(self)
        QApplication.instance().focusChanged.connect(self._keep_focus_clear)

    def show_message(self, text, undo=False, error=False, keep=False, closable=True, action=None):
        """Errors and `keep` messages stay until closed; the rest leave by themselves.

        `action` is a (label, callback) pair for a button beside Undo.
        """
        if error:
            colors = brand.ERROR_FILL, brand.ERROR_BORDER
        else:
            colors = brand.SAVED_FILL, brand.SAVED_BORDER
        # From the host: a widget with a style sheet of its own keeps its old palette.
        fill, border = (brand.pick(self.host, color) for color in colors)
        self.setStyleSheet(
            f"QFrame#SaveMessage {{ background: {fill}; border: 1px solid {border};"
            " border-radius: 6px; }"
        )
        self.label.setWordWrap(error or keep)
        self.label.setText(text)
        self.label.setToolTip("" if error or keep else text)
        self._action = action[1] if action else None
        self.action_button.setText(action[0] if action else "")
        self.action_button.setVisible(action is not None)
        self.undo_button.setVisible(undo)
        self.close_button.setVisible(closable)
        self.show()
        self.raise_()
        self.place()
        if error or keep:
            self.timer.stop()
        else:
            self.timer.start()

    def dismiss(self):
        self.timer.stop()
        self.hide()
        self.gone.emit()

    def room_needed(self):
        """Height a page must keep free at its end, so its last control can clear one line."""
        margins = self.layout().contentsMargins()
        line = max(self.undo_button.sizeHint().height(), self.close_button.sizeHint().height())
        return line + margins.top() + margins.bottom() + 2 * GAP

    def place(self):
        if self.isHidden():
            return
        corner = self.host.mapTo(self.parentWidget(), QPoint(0, 0))
        width = self.host.width() - 2 * SIDE_MARGIN
        layout = self.layout()
        if layout.hasHeightForWidth():
            height = layout.totalHeightForWidth(width)
        else:
            height = layout.totalSizeHint().height()
        height = min(height, self.host.height() - 2 * GAP)
        y = corner.y() + self.host.height() - height - GAP
        self.setGeometry(corner.x() + SIDE_MARGIN, y, width, height)
        self._keep_focus_clear()
        self.recheck.start()

    def eventFilter(self, watched, event):
        if watched is self.host and event.type() == QEvent.Resize:
            self.place()
        return False

    def _expire(self):
        # Close takes focus when Undo hides itself, and must not hold the message up.
        held = self.underMouse() or QApplication.focusWidget() is self.undo_button
        if held or not self.isActiveWindow():
            self.timer.start()
        else:
            self.dismiss()

    def _keep_focus_clear(self, *_widgets):
        focused = QApplication.focusWidget()
        if self.isHidden() or focused is None or not self.host.isAncestorOf(focused):
            return
        # Scrolling between press and release would lose the click.
        if QApplication.mouseButtons() != Qt.NoButton:
            return
        scroll = focused.parentWidget()
        while scroll is not None and not isinstance(scroll, QScrollArea):
            scroll = scroll.parentWidget()
        if scroll is None:
            return
        viewport = scroll.viewport()
        top = focused.mapTo(viewport, QPoint(0, 0)).y()
        bar_top = viewport.mapFromGlobal(self.mapToGlobal(QPoint(0, 0))).y()
        covered = top + focused.height() + GAP - bar_top
        if covered > 0:
            # Never past its own top: a tall table stays readable from its first row.
            bar = scroll.verticalScrollBar()
            bar.setValue(bar.value() + max(0, min(covered, top)))
