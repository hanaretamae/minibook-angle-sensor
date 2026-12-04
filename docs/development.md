# 開発ガイド

## 検証

リポジトリのルートで実行します。

```sh
nix flake check
```

次の検査を実行します。定義は [`flake.nix`](../flake.nix) の `checks` にあります。

- `package`: ビルドと `cargo test` (判定処理、引数、sysfs・udev の読み書き、SSDT の生成)
- `clippy`: `cargo clippy --all-targets -- -D warnings`
- `rustfmt`: `cargo fmt --check`
- `deny`: 依存のライセンスと取得元 ([`deny.toml`](../deny.toml))
- `ssdt`: [`acpi/ltsm.asl`](../acpi/ltsm.asl) を iasl でコンパイルし直し、テストが比べる `acpi/ltsm{0,1}.aml` と同じかを確認
- `nixfmt`: Nix ファイルの整形

既知の脆弱性は、RustSec のデータベースを取得する必要があるため `nix flake check` には含めていません。開発環境で実行します。

```sh
cargo audit
```

## 開発環境

```sh
nix develop
```

cargo、clippy、rustfmt、rust-analyzer、cargo-audit、cargo-deny が入ります。

## 構成

- [`src/tablet.rs`](../src/tablet.rs): ヒンジ角の計算と状態の判定。ハードウェアに触れない
- [`src/device.rs`](../src/device.rs): sysfs・procfs・udev データベースの読み取りと sysfs への書き込み
- [`src/acpi.rs`](../src/acpi.rs): LTSM を呼ぶ SSDT の生成と acpi_configfs への読み込み ([`acpi/`](../acpi) に ASL と iasl の出力)
- [`src/cli.rs`](../src/cli.rs): コマンドライン引数
- [`src/main.rs`](../src/main.rs): 計測のループ、状態の通知、終了時の安全策
- [`nix/package.nix`](../nix/package.nix)、[`nix/module.nix`](../nix/module.nix): Nix パッケージと NixOS モジュール
