// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import org.kde.kwin

SceneEffect {
    id: effect

    // Never shown; an effect must have one.
    delegate: Item {}

    // Ngó Sen's own name, which starts nothing when fcitx5 is not running.
    property DBusCall press: DBusCall {
        service: "io.github.ngosen.Clicks"
        path: "/clicks"
        dbusInterface: "io.github.ngosen.Clicks"
        method: "Pressed"
    }

    // KWin's word for "reconfigured", even with nothing to configure.
    onConfigurationChanged: effect.press.call()
}
