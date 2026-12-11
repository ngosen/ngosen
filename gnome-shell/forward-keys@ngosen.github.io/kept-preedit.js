// SPDX-License-Identifier: GPL-3.0-or-later

// When the user clicks another window, mutter commits a commit-mode preedit only after it has cut the old
// window off, so the word reaches no one. It goes in when that window has focus again.

// The window focus moves right after the reset that drops the word; a later move is the user's own.
const SWITCH_LIMIT_US = 200000;

export class KeptPreedit {
    constructor() {
        this._last = null;
        this._kept = null;
        // Whether mutter commits the word at the switch itself (mutter!4618), once an app has shown it.
        this.mutterDelivers = null;
    }

    learn(delivered) {
        this.mutterDelivers = delivered;
    }

    // The preedit as GNOME Shell last asked the app for its text, which it also does when it resets.
    seen(text, commitMode, window, now) {
        this._last = text && commitMode && window ? {text, window, time: now} : null;
    }

    committed() {
        this._last = null;
    }

    // Within one window the reset still reaches the app, which then gets the word from mutter.
    focusMoved(window, now) {
        const last = this._last;
        this._last = null;
        if (last && !this.mutterDelivers && last.window !== window && now - last.time < SWITCH_LIMIT_US)
            this._kept = {text: last.text, window: last.window};
    }

    putBack(text, window) {
        this._kept = {text, window};
    }

    // Another window leaves the word waiting: the user may come back to the one it was typed in.
    take(window) {
        if (!this._kept || this._kept.window !== window)
            return null;
        const {text} = this._kept;
        this._kept = null;
        return text;
    }
}

// cursor counts characters, as GNOME Shell gets it from mutter.
export function endsBeforeCursor(word, text, cursor) {
    if (!text)
        return false;
    return [...text].slice(0, cursor).join('').endsWith(word);
}
