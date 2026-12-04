# 使い方

## 仕組み

1. 画面側と本体側の加速度計 (IIO) を一定間隔で読み、ヒンジ角を求めます。
2. 蓋が閉じていれば `CLOSED`、ヒンジ角が 0 度付近なら `TABLET`、それ以外は `LAPTOP` と判定します。揺れや本体の傾きが大きいときは判定を見送ります。
3. 状態が変わると、ファームウェアの ACPI メソッド `\_SB.ACMK.LTSM` を呼びます (`TABLET` なら 1、それ以外は 0)。ファームウェアはキーボードとタッチパッドを止め (EC の `KBCD`)、タブレットモードのイベントを出します (`Notify (HIDD, 0xCC/0xCD)`)。
4. 終了時は必ず `LAPTOP` に戻します。

`LTSM` の呼び方は 2 つあります。選んだ理由は [ADR 0001](adr/0001-call-ltsm-via-acpi-configfs.md) にあります。

| 方式 | オプション | 必要なもの |
|---|---|---|
| configfs (既定) | `--ltsm-configfs /sys/kernel/config/acpi/table` | カーネル同梱の `acpi_configfs`。`LTSM` を呼ぶだけの SSDT ([`acpi/ltsm.asl`](../acpi/ltsm.asl)) を読み込み、すぐ外す |
| sysfs | `--tablet-mode-file /sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack` | 上流の `chuwi-ltsm-hack` カーネルモジュール |

## 前提

- 2 つ目の加速度計を登録し、`ACCEL_LOCATION` を付ける udev ルール (上流 [bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer) の `hack-driver/60-sensor-chuwi.rules` を参照)
- `intel-hid` の `enable_sw_tablet_mode=1`
- configfs 方式: `CONFIG_ACPI_CONFIGFS` と、カーネルの lockdown が無効であること
- sysfs 方式: 上流の `hack-driver` (`chuwi-ltsm-hack`)

## コマンド

```sh
angle-sensor --ltsm-configfs /sys/kernel/config/acpi/table
angle-sensor --ltsm-configfs /sys/kernel/config/acpi/table --reset   # ラップトップに戻して終了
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

オプションは [`nix/module.nix`](../nix/module.nix) を参照してください。`backend` で `configfs` (既定) と `sysfs` を選びます。パッケージは `packages.x86_64-linux.default` と `overlays.default` でも使えます。

### サービスの権限

- 専用のシステムユーザー `angle-sensor` で動き、root では動きません。
- configfs 方式: root 所有の `acpi/table` に項目を作るため `CAP_DAC_OVERRIDE` だけを持ちます。書き込めるのは `configfsDir` だけで、`/sys` と `/proc/sys` は読み取り専用です。`acpi_configfs` は起動時に読み込みます。
- sysfs 方式: 起動前に `chuwi_ltsm_hack` 属性のグループを `angle-sensor` に変え、グループに書き込みを許可します。特権は持ちません。
- 異常終了や SIGKILL のあとも、`ExecStopPost` で `angle-sensor --reset` を root で実行してラップトップモードに戻します。
- systemd のサンドボックスで、ネットワーク、デバイス、ホームディレクトリ、特権のあるシステムコールを使えなくしています。
