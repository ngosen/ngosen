// SPDX-License-Identifier: GPL-3.0-or-later
"use strict";

// Only this kind of effect sees the buttons, and only the other kind can call D-Bus: KWin passes
// "reconfigure" on from here to there.
effects.mouseChanged.connect(function (position, oldPosition, buttons, oldButtons) {
    if (buttons & ~oldButtons)
        effects.reconfigureEffect("ngosen_click_tell");
});
