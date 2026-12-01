// SPDX-License-Identifier: GPL-3.0-or-later

// A click inside an app's window reaches no handler of the shell, so the buttons are read from the seat: often
// while the pointer moves, since a click follows a move, and seldom while it rests.
export const MOVING_INTERVAL_MS = 10;
export const RESTING_INTERVAL_MS = 50;
const MOVING_US = 2000000;
// Ngó Sen asks again while keys are typed, so a watch nobody renews ends by itself.
const WATCH_US = 30000000;

export class ClickWatch {
    constructor() {
        this._until = 0;
    }

    // Starts the watch, or makes a running one last longer.
    renew(x, y, down, now) {
        if (now >= this._until)
            [this._x, this._y, this._down, this._movedAt, this._readAt] = [x, y, down, now - MOVING_US, now];
        this._until = now + WATCH_US;
    }

    stop() {
        this._until = 0;
    }

    // Takes one reading of the pointer. upAt is the time of the reading before, when a button now pressed was
    // still up. interval is the time to the next reading in ms, 0 once the watch ended.
    read(x, y, down, now) {
        if (now >= this._until)
            return {pressed: false, upAt: 0, interval: 0};
        const pressed = down && !this._down;
        const upAt = this._readAt;
        this._down = down;
        this._readAt = now;
        if (x !== this._x || y !== this._y || down)
            [this._x, this._y, this._movedAt] = [x, y, now];
        return {pressed, upAt, interval: now - this._movedAt < MOVING_US ? MOVING_INTERVAL_MS : RESTING_INTERVAL_MS};
    }
}
