// SPDX-License-Identifier: GPL-3.0-or-later
import assert from 'node:assert/strict';
import test from 'node:test';

import {ClickWatch, MOVING_INTERVAL_MS, RESTING_INTERVAL_MS} from '../../gnome-shell/forward-keys@ngosen.github.io/click-watch.js';

const MS = 1000;
const SECOND = 1000 * MS;
const FCITX = ':1.20';
const IBUS = ':1.31';

test('nothing is read before Ngó Sen asks', () => {
    const watch = new ClickWatch();
    assert.deepEqual(watch.read(10, 10, true, SECOND), {pressed: false, upAt: 0, interval: 0, callers: []});
});

test('a press is told once, however long the button stays down', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    assert.equal(watch.read(10, 10, true, 50 * MS).pressed, true);
    assert.equal(watch.read(10, 10, true, 60 * MS).pressed, false);
    assert.equal(watch.read(10, 10, false, 70 * MS).pressed, false);
    assert.equal(watch.read(10, 10, true, 80 * MS).pressed, true);
});

test('a button already down when the watch starts is not a press', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, true, 0);
    assert.equal(watch.read(10, 10, true, 50 * MS).pressed, false);
});

test('a resting pointer is read seldom, a moving one often', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    assert.equal(watch.read(10, 10, false, 50 * MS).interval, RESTING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 100 * MS).interval, MOVING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 2 * SECOND).interval, MOVING_INTERVAL_MS);
    assert.equal(watch.read(11, 10, false, 2 * SECOND + 100 * MS).interval, RESTING_INTERVAL_MS);
});

test('a click on a resting pointer makes the next readings come often', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    assert.deepEqual(watch.read(10, 10, true, 50 * MS), {pressed: true, upAt: 0, interval: MOVING_INTERVAL_MS, callers: [FCITX]});
});

// Ngó Sen drops a press when a key came after that time: which of the two was first is unknown.
test('a press comes with the time of the last reading that saw the button up', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 5 * MS);
    assert.equal(watch.read(10, 10, true, 55 * MS).upAt, 5 * MS);
    watch.read(10, 10, false, 65 * MS);
    watch.read(10, 10, false, 75 * MS);
    assert.equal(watch.read(10, 10, true, 400 * MS).upAt, 75 * MS);
});

test('the watch ends when Ngó Sen stops asking', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(FCITX, 10, 10, false, 20 * SECOND);
    assert.notEqual(watch.read(10, 10, false, 49 * SECOND).interval, 0);
    assert.equal(watch.read(10, 10, true, 50 * SECOND).interval, 0);
});

// The reading that would have found the watch ended goes on with the new one, so no second timer is needed.
test('a watch renewed after it ended reads again, the button held meanwhile not a press', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.read(10, 10, false, 29 * SECOND);
    watch.renew(FCITX, 10, 10, true, 31 * SECOND);
    assert.deepEqual(watch.read(10, 10, true, 31 * SECOND + 10 * MS), {pressed: false, upAt: 31 * SECOND, interval: MOVING_INTERVAL_MS, callers: []});
});

test('a stopped watch reads nothing', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.stopAll();
    assert.deepEqual(watch.read(10, 10, true, 50 * MS), {pressed: false, upAt: 0, interval: 0, callers: []});
});

test('a press goes to every caller still watching', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(IBUS, 10, 10, false, 10 * MS);
    assert.deepEqual(watch.read(10, 10, true, 50 * MS).callers, [FCITX, IBUS]);
});

test('a caller that stops asking is no longer told, while another still is', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(IBUS, 10, 10, false, 20 * SECOND);
    watch.read(10, 10, false, 31 * SECOND);
    assert.deepEqual(watch.read(10, 10, true, 31 * SECOND + 50 * MS).callers, [IBUS]);
});

test('a caller that left the bus is no longer told, and the others keep watching', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(IBUS, 10, 10, false, 0);
    watch.stop(FCITX);
    const reading = watch.read(10, 10, true, 50 * MS);
    assert.deepEqual(reading.callers, [IBUS]);
    assert.notEqual(reading.interval, 0);
});

test('a new caller joining a running watch does not restart its readings', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.read(10, 10, false, 50 * MS);
    watch.renew(IBUS, 10, 10, true, 60 * MS);
    assert.deepEqual(watch.read(10, 10, true, 100 * MS), {pressed: true, upAt: 50 * MS, interval: MOVING_INTERVAL_MS, callers: [FCITX, IBUS]});
});

test('the watch ends when the last caller leaves', () => {
    const watch = new ClickWatch();
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(IBUS, 10, 10, false, 0);
    watch.stop(FCITX);
    watch.stop(IBUS);
    assert.equal(watch.read(10, 10, true, 50 * MS).interval, 0);
});

test('a touch goes to every caller still watching', () => {
    const watch = new ClickWatch();
    assert.deepEqual(watch.touchCallers(0), []);
    watch.renew(FCITX, 10, 10, false, 0);
    watch.renew(IBUS, 10, 10, false, 20 * SECOND);
    assert.deepEqual(watch.touchCallers(29 * SECOND), [FCITX, IBUS]);
    assert.deepEqual(watch.touchCallers(31 * SECOND), [IBUS]);
});
