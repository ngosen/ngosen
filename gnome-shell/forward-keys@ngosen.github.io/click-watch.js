// SPDX-License-Identifier: GPL-3.0-or-later

// A click inside an app's window reaches no handler of the shell, so the buttons are read from the seat: often
// while the pointer moves, since a click follows a move, and seldom while it rests.
export const MOVING_INTERVAL_MS = 10;
export const RESTING_INTERVAL_MS = 50;
const MOVING_US = 2000000;
// Input methods ask again while keys are typed, so a watch nobody renews ends by itself.
const WATCH_US = 30000000;

// Each caller (a D-Bus unique name) holds its own watch, so one input method stopping or leaving the bus does
// not end another's, and a press goes only to the callers still watching.
export class ClickWatch {
    constructor() {
        this._until = new Map();
    }

    // Starts the caller's watch, or makes a running one last longer.
    renew(caller, x, y, down, now) {
        if (!this._watching(now))
            [this._x, this._y, this._down, this._movedAt, this._readAt] = [x, y, down, now - MOVING_US, now];
        this._until.set(caller, now + WATCH_US);
    }

    stop(caller) {
        this._until.delete(caller);
    }

    stopAll() {
        this._until.clear();
    }

    _watching(now) {
        for (const [caller, until] of this._until) {
            if (now >= until)
                this._until.delete(caller);
        }
        return this._until.size > 0;
    }

    // The callers to tell of a touch, which leaves the buttons up and so shows in no reading.
    touchCallers(now) {
        return this._watching(now) ? [...this._until.keys()] : [];
    }

    // Takes one reading of the pointer. upAt is the time of the reading before, when a button now pressed was
    // still up. callers are the ones to tell of a press. interval is the time to the next reading in ms, 0 once
    // every watch ended.
    read(x, y, down, now) {
        if (!this._watching(now))
            return {pressed: false, upAt: 0, interval: 0, callers: []};
        const pressed = down && !this._down;
        const upAt = this._readAt;
        this._down = down;
        this._readAt = now;
        if (x !== this._x || y !== this._y || down)
            [this._x, this._y, this._movedAt] = [x, y, now];
        return {
            pressed,
            upAt,
            interval: now - this._movedAt < MOVING_US ? MOVING_INTERVAL_MS : RESTING_INTERVAL_MS,
            callers: pressed ? [...this._until.keys()] : [],
        };
    }
}
