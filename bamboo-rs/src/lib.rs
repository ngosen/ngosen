// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Per-key typing logic of Ngó Sen on top of the `bamboo-core` crate, exported with the C
//! interface in `include/bamboo-core.h` and as Rust in [`typing`].

// The C interface is for fcitx5 and IBus on Linux; other platforms take the crate as Rust.
#![cfg_attr(
    any(not(unix), target_os = "android"),
    allow(dead_code, unused_imports)
)]

mod chat_words;
mod convert;
mod dry;
mod engine;
#[cfg(all(unix, not(target_os = "android")))]
mod ffi;
#[cfg(all(unix, not(target_os = "android")))]
mod handles;
mod latex;
mod learned;
mod macro_table;
mod shorthand;
mod spelling;
pub mod swipe;
mod syllable;
mod text;
mod time_format;
pub mod typing;

#[cfg(all(unix, not(target_os = "android")))]
pub use ffi::*;

/// The engine this crate is built on, at the version it was built with, for programs that take
/// the crate as Rust.
pub use bamboo_core;
