# ライセンスと上流からの変更

このプログラムは GPL-2.0-or-later です。条文は [`LICENSE`](../LICENSE) にあります。

Richard Halkyard による `angle-sensor.py` ([bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer)、Copyright 2024、GPL-2.0-or-later) の派生物です。各ソースファイルの先頭に、元の著作権表示と SPDX 識別子を残しています。

## 上流からの変更 (2026-12、hanaretamae)

GPLv2 第 2 条 (a) に従い、変更点と日付を記録します。

- Python から Rust に書き直した。numpy と pyudev を使わず、udev のプロパティは `/run/udev/data` から読む。
- sysfs に直接書く `--tablet-mode-file` を加えた (トリガーコマンドも引き続き使える)。
- acpi_configfs で SSDT を読み込んで LTSM を呼ぶ `--ltsm-configfs` と、ラップトップに戻して終了する `--reset` を加えた ([ADR 0001](adr/0001-call-ltsm-via-acpi-configfs.md))。
- 加速度計と蓋スイッチのファイルを開いたままにして読み直すようにした。`in_accel_scale` は起動時に 1 回だけ読む。
- トリガーコマンドを実行できないときも、終了せずにログに残して動き続ける。
- `--interval` に範囲外の値を渡すと、起動時にエラーにする。
- 判定処理のロジック (しきい値、ヒステリシス、揺れと傾きによる見送り) は変えていない。

## 依存のライセンス

依存するクレート (`signal-hook`、`signal-hook-registry`、`libc`、`errno`) は MIT OR Apache-2.0 で、MIT を選べるため GPL-2.0-or-later と組み合わせられます。`nix flake check` の `deny` で検査しています ([`deny.toml`](../deny.toml))。
