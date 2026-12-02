// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Per-key typing logic of Ngó Sen on top of the `bamboo-core` crate, exported with the C
//! interface in `include/bamboo-core.h`.

mod convert;
mod engine;
mod ffi;
mod handles;
mod learned;
mod macro_table;
mod shorthand;
mod spelling;
mod syllable;
mod text;
mod time_format;

pub use ffi::*;
