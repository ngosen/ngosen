// SPDX-License-Identifier: GPL-3.0-or-later
import assert from 'node:assert/strict';
import test from 'node:test';

import {PressCallers} from '../../gnome-shell/forward-keys@ngosen.github.io/press-callers.js';

// The names the extension watches; owning another one gives no right to press keys.
const FCITX = 'org.fcitx.Fcitx5';
const IBUS_ENGINE = 'io.github.ngosen.IBusEngine';

test('fcitx5 may press keys', () => {
    const callers = new PressCallers();
    callers.setOwner(FCITX, ':1.10');
    assert.equal(callers.allows(':1.10'), true);
});

test('the IBus engine may press keys', () => {
    const callers = new PressCallers();
    callers.setOwner(IBUS_ENGINE, ':1.20');
    assert.equal(callers.allows(':1.20'), true);
});

test('other programs may not', () => {
    const callers = new PressCallers();
    callers.setOwner(FCITX, ':1.10');
    callers.setOwner(IBUS_ENGINE, ':1.20');
    assert.equal(callers.allows(':1.30'), false);
    assert.equal(callers.allows(null), false);
    assert.equal(callers.allows(''), false);
});

test('a program that gave up its name may no longer press keys', () => {
    const callers = new PressCallers();
    callers.setOwner(IBUS_ENGINE, ':1.20');
    callers.setOwner(IBUS_ENGINE, null);
    assert.equal(callers.allows(':1.20'), false);
});

test('owning another name gives no right to press keys', () => {
    const callers = new PressCallers();
    callers.setOwner('org.example.Keys', ':1.40');
    assert.equal(callers.allows(':1.40'), false);
});
