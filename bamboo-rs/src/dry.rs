// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Trying keys on a copy of an engine. The copy shares the learned store and the chat
//! abbreviation counts with the engine it was made from, so while a try runs on this thread,
//! everything that writes to them leaves them as they are.

use std::cell::Cell;

thread_local! {
    static DRY: Cell<bool> = const { Cell::new(false) };
}

/// Whether a try runs on this thread: shared stores must not change.
pub(crate) fn is_dry() -> bool {
    DRY.with(Cell::get)
}

/// Keeps shared stores as they are until dropped.
pub(crate) struct Dry(bool);

impl Dry {
    pub(crate) fn enter() -> Dry {
        Dry(DRY.with(|dry| dry.replace(true)))
    }
}

impl Drop for Dry {
    fn drop(&mut self) {
        DRY.with(|dry| dry.set(self.0));
    }
}
