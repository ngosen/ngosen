// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Per-key typing logic of Ngó Sen on top of the `bamboo-core` crate, exported with the C
//! interface in `include/bamboo-core.h` and as Rust in [`typing`].

// The C interface is for fcitx5 and IBus on Linux; other platforms take the crate as Rust.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

mod chat_words;
mod convert;
mod dry;
mod engine;
#[cfg(unix)]
mod ffi;
#[cfg(unix)]
mod handles;
mod latex;
mod learned;
mod macro_table;
mod shorthand;
mod spelling;
mod syllable;
mod text;
mod time_format;
pub mod typing;

#[cfg(unix)]
pub use ffi::*;

/// The engine this crate is built on, at the version it was built with, for programs that take
/// the crate as Rust.
pub use bamboo_core;
