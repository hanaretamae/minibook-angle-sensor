// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2026 hanaretamae
//
// 標準エラーへのログ。systemd のもとでは journald に入る。
// 先頭の <N> は sd-daemon(3) の優先度で、journald がログレベルとして扱う。

use std::sync::atomic::{AtomicBool, Ordering};

static DEBUG: AtomicBool = AtomicBool::new(false);

pub fn set_debug(on: bool) {
    DEBUG.store(on, Ordering::Relaxed);
}

pub fn debug_enabled() -> bool {
    DEBUG.load(Ordering::Relaxed)
}

macro_rules! error {
    ($($arg:tt)*) => { eprintln!("<3>{}", format_args!($($arg)*)) };
}
macro_rules! warn {
    ($($arg:tt)*) => { eprintln!("<4>{}", format_args!($($arg)*)) };
}
macro_rules! info {
    ($($arg:tt)*) => { eprintln!("<6>{}", format_args!($($arg)*)) };
}
macro_rules! debug {
    ($($arg:tt)*) => {
        if $crate::log::debug_enabled() {
            eprintln!("<7>{}", format_args!($($arg)*))
        }
    };
}
