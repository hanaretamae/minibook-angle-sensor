// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2024 Richard Halkyard <rhalkyard@gmail.com>
// Copyright 2026 hanaretamae
//
// コマンドライン引数。angle-sensor.py と同じ引数に、状態の伝え方
// (--ltsm-configfs, --tablet-mode-file) と --reset を加えた。

use std::path::PathBuf;

use crate::tablet::{Matrix3, Params, parse_mount_matrix};

pub const USAGE: &str = "\
使い方: angle-sensor [オプション] [トリガーコマンド]

2 つの加速度計を持つ 2-in-1 (Chuwi MiniBook X) のタブレットモード判定デーモン。
状態が変わると、ファームウェアの LTSM を呼び (TABLET なら 1、それ以外は 0)、
トリガーコマンドに旧状態と新状態 (UNKNOWN, CLOSED, LAPTOP, TABLET) を
引数として付けて実行する。終了時は必ず LAPTOP に戻す。

調整値:
  --interval SECONDS          計測の間隔 (既定: 0.5)
  --threshold DEGREES         タブレットモードに入るヒンジ角 (既定: 45)
  --hysteresis DEGREES        タブレットモードから出るときのヒステリシス (既定: 20)
  --tilt-threshold DEGREES    本体が水平から傾いたときに判定を止める角度 (既定: 20)
  --jerk-threshold M/S^3      揺れで判定を止める加速度の変化率 (既定: 6)

ハードウェア:
  --display-accel PATH        画面側の加速度計 (/dev/iio:deviceN か sysfs のパス。
                              既定: udev の ACCEL_LOCATION=display)
  --display-transform MATRIX  画面側に掛ける行列 (既定: udev の ACCEL_MOUNT_MATRIX)
  --base-accel PATH           本体側の加速度計 (既定: udev の ACCEL_LOCATION=base)
  --base-transform MATRIX     本体側に掛ける行列 (既定: udev の ACCEL_MOUNT_MATRIX)
  --lid-switch PATH           蓋スイッチの procfs (既定: /proc/acpi/button/lid/LID0)

状態の伝え方 (LTSM の呼び方):
  --ltsm-configfs DIR         acpi_configfs で SSDT を読み込んで LTSM を呼ぶ
                              (DIR は通常 /sys/kernel/config/acpi/table)
  --tablet-mode-file PATH     状態を書く sysfs のファイル
                              (例: /sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack)

  --reset                     センサーを読まずにラップトップモードに戻して終了する
  --debug                     計測値を表示する
  -h, --help                  この説明を表示する
";

#[derive(Debug)]
pub struct Args {
    pub interval: f64,
    pub params: Params,
    pub display_accel: Option<String>,
    pub display_transform: Option<Matrix3>,
    pub base_accel: Option<String>,
    pub base_transform: Option<Matrix3>,
    pub lid_switch: PathBuf,
    pub ltsm_configfs: Option<PathBuf>,
    pub tablet_mode_file: Option<PathBuf>,
    pub reset: bool,
    pub debug: bool,
    pub trigger_command: Option<Vec<String>>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            interval: 0.5,
            params: Params {
                threshold: 45.0,
                hysteresis: 20.0,
                tilt_threshold: 20.0,
                jerk_threshold: 6.0,
            },
            display_accel: None,
            display_transform: None,
            base_accel: None,
            base_transform: None,
            lid_switch: "/proc/acpi/button/lid/LID0".into(),
            ltsm_configfs: None,
            tablet_mode_file: None,
            reset: false,
            debug: false,
            trigger_command: None,
        }
    }
}

/// 引数を読む。--help のときは `Ok(None)` を返す。
pub fn parse(mut argv: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut args = Args::default();

    while let Some(arg) = argv.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_owned(), Some(v.to_owned())),
            _ => (arg.clone(), None),
        };
        let mut value = || {
            inline
                .clone()
                .or_else(|| argv.next())
                .ok_or_else(|| format!("{name} に値がありません"))
        };
        let number = |v: String| {
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("{name} の値 {v:?} は数値ではありません"))
        };
        match name.as_str() {
            "-h" | "--help" => return Ok(None),
            "--debug" => args.debug = true,
            "--reset" => args.reset = true,
            "--interval" => args.interval = number(value()?)?,
            "--threshold" => args.params.threshold = number(value()?)?,
            "--hysteresis" => args.params.hysteresis = number(value()?)?,
            "--tilt-threshold" => args.params.tilt_threshold = number(value()?)?,
            "--jerk-threshold" => args.params.jerk_threshold = number(value()?)?,
            "--display-accel" => args.display_accel = Some(value()?),
            "--display-transform" => args.display_transform = Some(parse_mount_matrix(&value()?)?),
            "--base-accel" => args.base_accel = Some(value()?),
            "--base-transform" => args.base_transform = Some(parse_mount_matrix(&value()?)?),
            "--lid-switch" => args.lid_switch = value()?.into(),
            "--tablet-mode-file" => args.tablet_mode_file = Some(value()?.into()),
            "--ltsm-configfs" => args.ltsm_configfs = Some(value()?.into()),
            s if s.starts_with('-') && s != "-" => return Err(format!("不明なオプション {s}")),
            _ => {
                if args.trigger_command.is_some() {
                    return Err(format!("余分な引数 {arg}"));
                }
                // Python 版は shlex.split で分割する。引用符には対応せず空白で分ける。
                let words: Vec<String> = arg.split_whitespace().map(str::to_owned).collect();
                if words.is_empty() {
                    return Err("トリガーコマンドが空です".into());
                }
                args.trigger_command = Some(words);
            }
        }
    }
    // Duration::from_secs_f64 は負や巨大な値で panic するので先に弾く
    // 0 だと待たずに回り続けるので正の値だけにする
    if !(args.interval > 0.0 && args.interval <= 3600.0) {
        return Err("--interval は 0 より大きく 3600 以下にしてください".into());
    }
    Ok(Some(args))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Option<Args>, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_options_used_by_the_service() {
        let a = parse_strs(&[
            "--interval",
            "0.5",
            "--threshold=40",
            "--hysteresis",
            "15",
            "--base-accel",
            "/dev/iio:device1",
            "--display-transform",
            "1,0,0;0,1,0;0,0,1",
            "--tablet-mode-file",
            "/sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack",
            "--ltsm-configfs",
            "/sys/kernel/config/acpi/table",
            "--reset",
            "/run/current-system/sw/bin/chuwi-tablet-control",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(a.interval, 0.5);
        assert_eq!(a.params.threshold, 40.0);
        assert_eq!(a.params.hysteresis, 15.0);
        assert_eq!(a.params.jerk_threshold, 6.0);
        assert_eq!(a.base_accel.as_deref(), Some("/dev/iio:device1"));
        assert_eq!(a.display_accel, None);
        assert_eq!(
            a.display_transform,
            Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
        );
        assert_eq!(
            a.tablet_mode_file.as_deref(),
            Some("/sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack".as_ref())
        );
        assert_eq!(
            a.ltsm_configfs.as_deref(),
            Some("/sys/kernel/config/acpi/table".as_ref())
        );
        assert!(a.reset);
        assert!(!a.debug);
        assert_eq!(
            a.trigger_command,
            Some(vec![
                "/run/current-system/sw/bin/chuwi-tablet-control".into()
            ])
        );
    }

    #[test]
    fn trigger_command_is_split_on_whitespace() {
        let a = parse_strs(&["sudo  ctl -v"]).unwrap().unwrap();
        assert_eq!(
            a.trigger_command,
            Some(vec!["sudo".into(), "ctl".into(), "-v".into()])
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        for bad in [
            &["--threshold"][..],
            &["--threshold", "abc"],
            &["--threshold", "nan"],
            &["--interval", "-1"],
            &["--interval", "0"],
            &["--interval", "1e300"],
            &["--base-transform", "1,0,0"],
            &["--unknown"],
            &["a", "b"],
            &["   "],
        ] {
            assert!(parse_strs(bad).is_err(), "{bad:?} が通ってしまう");
        }
        assert!(parse_strs(&["--help"]).unwrap().is_none());
    }
}
