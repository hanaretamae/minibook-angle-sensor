// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2024 Richard Halkyard <rhalkyard@gmail.com>
// Copyright 2026 hanaretamae
//
// 2 つの加速度計を持つ 2-in-1 (Chuwi MiniBook X) のヒンジ角を監視し、
// タブレットモードを切り替える常駐プログラム。
// bazmonk/minibook-dual-accelerometer の angle-sensor.py を Rust に移植し、
// sysfs への直接の書き込みなどを加えた。変更点は README.md を参照。

#[macro_use]
mod log;
mod cli;
mod device;
mod tablet;

use std::panic::{self, AssertUnwindSafe};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use device::{Accel, LidSwitch, TabletModeFile};
use tablet::{Matrix3, Outcome, TabletState, Tracker, Vec3, magnitude};

/// 状態の変化を外に伝える (sysfs への書き込みとトリガーコマンド)
struct Notifier {
    file: Option<TabletModeFile>,
    command: Option<Vec<String>>,
}

impl Notifier {
    fn notify(&self, old: TabletState, new: TabletState) {
        info!("状態が変わりました: {old} -> {new}");
        if let Some(file) = &self.file
            && let Err(e) = file.write(new == TabletState::Tablet)
        {
            error!("{e}");
        }
        if let Some((program, rest)) = self.command.as_deref().and_then(<[String]>::split_first) {
            debug!("トリガーコマンドを実行します: {program} {rest:?} {old} {new}");
            match Command::new(program)
                .args(rest)
                .args([old.name(), new.name()])
                .status()
            {
                Ok(status) if status.success() => {}
                Ok(status) => error!("トリガーコマンド {program} が失敗しました: {status}"),
                Err(e) => error!("トリガーコマンド {program} を実行できません: {e}"),
            }
        }
    }
}

fn open_accel(
    location: &str,
    path: Option<&str>,
    matrix: Option<Matrix3>,
) -> Result<Accel, String> {
    let accel = Accel::open(location, path, matrix)?;
    info!(
        "{location} の加速度計に {} を使います (変換行列: {:?})",
        accel.sys_path().display(),
        accel.transform()
    );
    Ok(accel)
}

fn fmt_vec(v: Vec3) -> String {
    format!(
        "{:9.4} {:9.4} {:9.4}        |{:9.4}|",
        v[0],
        v[1],
        v[2],
        magnitude(v)
    )
}

struct Sensors {
    display: Accel,
    base: Accel,
    lid: LidSwitch,
}

/// 1 回計測して判定し、状態が変われば通知する
fn step(
    sensors: &Sensors,
    tracker: &mut Tracker,
    notifier: &Notifier,
    elapsed: Option<f64>,
) -> Result<(), String> {
    let display = sensors.display.read()?;
    let base = sensors.base.read()?;
    let mut lid_error = None;
    let (r, outcome) = tracker.observe(display, base, elapsed, || {
        sensors.lid.is_closed().unwrap_or_else(|e| {
            lid_error = Some(e);
            false
        })
    });
    if let Some(e) = lid_error {
        return Err(e);
    }

    debug!("Display vector: {}", fmt_vec(r.display));
    debug!("Base vector:    {}", fmt_vec(r.base));
    debug!("Jerk vector:    {}", fmt_vec(r.jerk));
    debug!("Display yz:     {:9.4}", r.display_angle);
    debug!("Base yz:        {:9.4}", r.base_angle);
    debug!("Base xz (tilt): {:9.4}", r.base_tilt);
    debug!("Hinge angle:    {:9.4}", r.hinge_angle);
    match outcome {
        Outcome::TooMuchJerk => debug!("揺れが大きいので判定を見送ります"),
        Outcome::TooMuchTilt => debug!("傾きが大きいので判定を見送ります"),
        Outcome::Evaluated(state) => {
            debug!("判定: {state}");
            if let Some((old, new)) = tracker.update(state) {
                notifier.notify(old, new);
            }
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let Some(args) = cli::parse(std::env::args().skip(1))? else {
        print!("{}", cli::USAGE);
        return Ok(());
    };
    log::set_debug(args.debug);

    let sensors = Sensors {
        display: open_accel(
            "display",
            args.display_accel.as_deref(),
            args.display_transform,
        )?,
        base: open_accel("base", args.base_accel.as_deref(), args.base_transform)?,
        lid: LidSwitch::open(&args.lid_switch)?,
    };
    let notifier = Notifier {
        file: args.tablet_mode_file.map(TabletModeFile::new),
        command: args.trigger_command,
    };
    if let Some(f) = &notifier.file {
        info!("状態を {} に書きます", f.path().display());
    }
    if notifier.file.is_none() && notifier.command.is_none() {
        warn!("--tablet-mode-file もトリガーコマンドもないので、判定結果を表示するだけです");
    }

    let stop = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(sig, Arc::clone(&stop))
            .map_err(|e| format!("シグナルを登録できません: {e}"))?;
    }

    let mut tracker = Tracker::new(args.params);
    let interval = Duration::from_secs_f64(args.interval);
    let mut last_poll: Option<Instant> = None;

    // panic しても下の安全策を実行するため、ループの panic を捕まえる
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            let elapsed = last_poll.map(|t| now.duration_since(t).as_secs_f64());
            last_poll = Some(now);
            step(&sensors, &mut tracker, &notifier, elapsed)?;
            std::thread::sleep(interval);
        }
        Ok(())
    }))
    .unwrap_or_else(|_| Err("内部エラーで停止しました".into()));

    // タブレットモードではファームウェアがキーボードとタッチパッドを止めるので、
    // 終了時は (エラーでも) 必ずラップトップモードに戻す
    if let Some((old, new)) = tracker.update(TabletState::Laptop) {
        notifier.notify(old, new);
    }
    result
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            error!("{e}");
            ExitCode::FAILURE
        }
    }
}
