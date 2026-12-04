# minibook-angle-sensor

Chuwi MiniBook X の 2 つの加速度計からヒンジ角を求め、タブレットモードを切り替える常駐プログラムです。
[bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer) の `angle-sensor.py` を Rust に移植しました。

Hinge-angle / tablet-mode detection daemon for the Chuwi MiniBook X, ported to Rust from `angle-sensor.py` in bazmonk/minibook-dual-accelerometer.

## 仕組み

1. 画面側と本体側の加速度計 (IIO) を一定間隔で読み、ヒンジ角を求めます。
2. 蓋が閉じていれば `CLOSED`、ヒンジ角が 0 度付近なら `TABLET`、それ以外は `LAPTOP` と判定します。揺れや本体の傾きが大きいときは判定を見送ります。
3. 状態が変わると `--tablet-mode-file` に `1` (TABLET) か `0` を書きます。既定の用途では、上流の `chuwi-ltsm-hack` カーネルモジュールの属性 `/sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack` に書き、ファームウェアの ACPI メソッド `LTSM` を呼びます。ファームウェアはキーボードとタッチパッドを止め、タブレットモードのイベントを出します。
4. 終了時は必ず `LAPTOP` に戻します。

## 前提

- 上流の `hack-driver` (`chuwi-ltsm-hack`) カーネルモジュール
- 2 つ目の加速度計を登録し、`ACCEL_LOCATION` を付ける udev ルール (上流の `hack-driver/60-sensor-chuwi.rules` を参照)
- `intel-hid` の `enable_sw_tablet_mode=1`

## 使い方

```sh
angle-sensor --tablet-mode-file /sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack
angle-sensor --help
```

Python 版の引数とトリガーコマンドの呼び出し方 (`コマンド 旧状態 新状態`) にも対応しています。

## NixOS

```nix
{
  inputs.minibook-angle-sensor = {
    url = "github:hanaretamae/minibook-angle-sensor";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, minibook-angle-sensor, ... }: {
    nixosConfigurations.minibook = nixpkgs.lib.nixosSystem {
      modules = [
        minibook-angle-sensor.nixosModules.default
        {
          services.minibook-angle-sensor.enable = true;
          # 起動のきっかけはホスト側で決める (例: udev ルールの ENV{SYSTEMD_WANTS})
          systemd.services.minibook-angle-sensor.wantedBy = [ "multi-user.target" ];
        }
      ];
    };
  };
}
```

オプションは [`nix/module.nix`](nix/module.nix) を参照してください。パッケージは `packages.x86_64-linux.default` と `overlays.default` でも使えます。

### サービスの権限

- 専用のシステムユーザー `angle-sensor` で動き、root では動きません。
- 起動前に、`chuwi_ltsm_hack` 属性 (root のみ書き込み可) のグループを `angle-sensor` に変え、グループに書き込みを許可します。
- 異常終了や SIGKILL のあとも、`ExecStopPost` で属性に `0` を書いてラップトップモードに戻します。
- systemd のサンドボックスで、ネットワーク、デバイス、ホームディレクトリ、特権のあるシステムコールを使えなくしています。

## 開発

```sh
nix flake check   # ビルド、cargo test、clippy、rustfmt、cargo-deny (依存のライセンス)、nixfmt
nix develop       # cargo、clippy、rust-analyzer、cargo-audit、cargo-deny
cargo audit       # 既知の脆弱性 (RustSec のデータベースを取得する)
```

## ライセンス

GPL-2.0-or-later です。条文は [`LICENSE`](LICENSE) にあります。

このプログラムは、Richard Halkyard による `angle-sensor.py` (Copyright 2024、GPL-2.0-or-later) の派生物です。

### 上流からの変更 (2026-12、hanaretamae)

- Python から Rust に書き直した。numpy と pyudev を使わず、udev のプロパティは `/run/udev/data` から読む。
- sysfs に直接書く `--tablet-mode-file` を加えた (トリガーコマンドも引き続き使える)。
- 加速度計と蓋スイッチのファイルを開いたままにして読み直すようにした。`in_accel_scale` は起動時に 1 回だけ読む。
- トリガーコマンドを実行できないときも、終了せずにログに残して動き続ける。
- `--interval` に範囲外の値を渡すと、起動時にエラーにする。
- 判定処理のロジック (しきい値、ヒステリシス、揺れと傾きによる見送り) は変えていない。

依存するクレート (`signal-hook`、`signal-hook-registry`、`libc`、`errno`) は MIT OR Apache-2.0 で、GPL-2.0-or-later と組み合わせられます。`nix flake check` の `deny` で検査しています。
