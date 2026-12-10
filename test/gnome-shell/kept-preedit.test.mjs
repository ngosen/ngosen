// SPDX-License-Identifier: GPL-3.0-or-later
import assert from 'node:assert/strict';
import test from 'node:test';

import {KeptPreedit} from '../../gnome-shell/forward-keys@ngosen.github.io/kept-preedit.js';

const KATE = {title: 'Kate'};
const EDITOR = {title: 'Text Editor'};

function switchedAway(kept, text = 'hoàng') {
    kept.seen(text, true, KATE, 1000);
    kept.focusMoved(EDITOR, 18000);
}

test('a word underlined when another window takes focus goes in when its window is back', () => {
    const kept = new KeptPreedit();
    switchedAway(kept);
    assert.equal(kept.take(EDITOR), null);
    assert.equal(kept.take(KATE), 'hoàng');
    assert.equal(kept.take(KATE), null);
});

// Mutter commits it itself there: keeping it as well would type the word twice.
test('focus that stays in the window keeps nothing', () => {
    const kept = new KeptPreedit();
    kept.seen('hoàng', true, KATE, 1000);
    kept.focusMoved(KATE, 18000);
    assert.equal(kept.take(KATE), null);
});

test('a word committed before the switch is not kept', () => {
    const kept = new KeptPreedit();
    kept.seen('hoàng', true, KATE, 1000);
    kept.committed();
    kept.focusMoved(EDITOR, 18000);
    assert.equal(kept.take(KATE), null);
});

test('a preedit gone before the switch is not kept', () => {
    const kept = new KeptPreedit();
    kept.seen('hoàng', true, KATE, 1000);
    kept.seen(null, true, KATE, 2000);
    kept.focusMoved(EDITOR, 18000);
    assert.equal(kept.take(KATE), null);
});

test('a preedit the input method asked to clear is not kept', () => {
    const kept = new KeptPreedit();
    kept.seen('hoàng', false, KATE, 1000);
    kept.focusMoved(EDITOR, 18000);
    assert.equal(kept.take(KATE), null);
});

// The word was then left in place by a reset within the window, which mutter did deliver.
test('a switch long after the last reset keeps nothing', () => {
    const kept = new KeptPreedit();
    kept.seen('hoàng', true, KATE, 1000);
    kept.focusMoved(EDITOR, 5000000);
    assert.equal(kept.take(KATE), null);
});

test('a later switch away keeps the newer word', () => {
    const kept = new KeptPreedit();
    switchedAway(kept, 'xin');
    switchedAway(kept, 'chào');
    assert.equal(kept.take(KATE), 'chào');
});
