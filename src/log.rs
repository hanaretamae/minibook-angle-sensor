// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2026 hanaretamae
//
// 標準エラーへのログ。journald に出しているとき (JOURNAL_STREAM がある) は
// 先頭に sd-daemon(3) の優先度 <N> を付け、journald にログレベルとして扱わせる。

use std::sync::atomic::{AtomicBool, Ordering};

static DEBUG: AtomicBool = AtomicBool::new(false);
static JOURNAL: AtomicBool = AtomicBool::new(false);

pub fn init(debug: bool) {
    DEBUG.store(debug, Ordering::Relaxed);
    JOURNAL.store(
        std::env::var_os("JOURNAL_STREAM").is_some(),
        Ordering::Relaxed,
    );
}

pub fn debug_enabled() -> bool {
    DEBUG.load(Ordering::Relaxed)
}

/// ログの先頭に付ける文字列。priority は syslog の優先度 (3 = err, 4 = warning, ...)。
pub fn prefix(priority: u8) -> &'static str {
    match (JOURNAL.load(Ordering::Relaxed), priority) {
        (true, 3) => "<3>",
        (true, 4) => "<4>",
        (true, 6) => "<6>",
        (true, _) => "<7>",
        (false, 3) => "エラー: ",
        (false, 4) => "警告: ",
        (false, _) => "",
    }
}

macro_rules! error {
    ($($arg:tt)*) => { eprintln!("{}{}", $crate::log::prefix(3), format_args!($($arg)*)) };
}
macro_rules! warn {
    ($($arg:tt)*) => { eprintln!("{}{}", $crate::log::prefix(4), format_args!($($arg)*)) };
}
macro_rules! info {
    ($($arg:tt)*) => { eprintln!("{}{}", $crate::log::prefix(6), format_args!($($arg)*)) };
}
macro_rules! debug {
    ($($arg:tt)*) => {
        if $crate::log::debug_enabled() {
            eprintln!("{}{}", $crate::log::prefix(7), format_args!($($arg)*))
        }
    };
}
