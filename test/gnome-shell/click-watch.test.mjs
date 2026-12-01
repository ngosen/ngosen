// SPDX-License-Identifier: GPL-3.0-or-later
import assert from 'node:assert/strict';
import test from 'node:test';

import {ClickWatch, MOVING_INTERVAL_MS, RESTING_INTERVAL_MS} from '../../gnome-shell/forward-keys@ngosen.github.io/click-watch.js';

const MS = 1000;
const SECOND = 1000 * MS;

test('nothing is read before Ngó Sen asks', () => {
    const watch = new ClickWatch();
    assert.deepEqual(watch.read(10, 10, true, SECOND), {pressed: false, upAt: 0, interval: 0});
});

test('a press is told once, however long the button stays down', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    assert.equal(watch.read(10, 10, true, 50 * MS).pressed, true);
    assert.equal(watch.read(10, 10, true, 60 * MS).pressed, false);
    assert.equal(watch.read(10, 10, false, 70 * MS).pressed, false);
    assert.equal(watch.read(10, 10, true, 80 * MS).pressed, true);
});

test('a button already down when the watch starts is not a press', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, true, 0);
    assert.equal(watch.read(10, 10, true, 50 * MS).pressed, false);
});

test('a resting pointer is read seldom, a moving one often', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    assert.equal(watch.read(10, 10, false, 50 * MS).interval, RESTING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 100 * MS).interval, MOVING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 2 * SECOND).interval, MOVING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 2 * SECOND + 100 * MS).interval, RESTING_INTERVAL_MS);
});

test('a click on a resting pointer makes the next readings come often', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    assert.deepEqual(watch.read(10, 10, true, 50 * MS), {pressed: true, upAt: 0, interval: MOVING_INTERVAL_MS});
});

// Ngó Sen drops a press when a key came after that time: which of the two was first is unknown.
test('a press comes with the time of the last reading that saw the button up', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 5 * MS);
    assert.equal(watch.read(10, 10, true, 55 * MS).upAt, 5 * MS);
    watch.read(10, 10, false, 65 * MS);
    watch.read(10, 10, false, 75 * MS);
    assert.equal(watch.read(10, 10, true, 400 * MS).upAt, 75 * MS);
});

test('the watch ends when Ngó Sen stops asking', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    watch.renew(10, 10, false, 20 * SECOND);
    assert.notEqual(watch.read(10, 10, false, 49 * SECOND).interval, 0);
    assert.equal(watch.read(10, 10, true, 50 * SECOND).interval, 0);
});

// The reading that would have found the watch ended goes on with the new one, so no second timer is needed.
test('a watch renewed after it ended reads again, the button held meanwhile not a press', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    watch.read(10, 10, false, 29 * SECOND);
    watch.renew(10, 10, true, 31 * SECOND);
    assert.deepEqual(watch.read(10, 10, true, 31 * SECOND + 10 * MS), {pressed: false, upAt: 31 * SECOND, interval: MOVING_INTERVAL_MS});
});

test('a stopped watch reads nothing', () => {
    const watch = new ClickWatch();
    watch.renew(10, 10, false, 0);
    watch.stop();
    assert.deepEqual(watch.read(10, 10, true, 50 * MS), {pressed: false, upAt: 0, interval: 0});
});
