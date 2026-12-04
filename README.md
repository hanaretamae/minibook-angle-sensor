# minibook-angle-sensor

Chuwi MiniBook X の 2 つの加速度計からヒンジ角を求め、タブレットモードを切り替える常駐プログラムです。
[bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer) の `angle-sensor.py` を Rust に移植しました。

Hinge-angle / tablet-mode detection daemon for the Chuwi MiniBook X, ported to Rust from `angle-sensor.py` in bazmonk/minibook-dual-accelerometer.

```sh
nix build          # パッケージ (bin/angle-sensor)
nix flake check    # ビルド、テスト、Lint、依存のライセンス検査
```

## 文書

- [docs/usage.md](docs/usage.md): 仕組み、前提、コマンドと NixOS モジュールの使い方、サービスの権限
- [docs/development.md](docs/development.md): 検証と開発環境のコマンド、ソースの構成
- [docs/license.md](docs/license.md): ライセンス、上流からの変更点、依存のライセンス
- [docs/adr/](docs/adr/): 設計判断の記録 (ADR)

## AIエージェント向け指示

- [AGENTS.md](AGENTS.md): AIエージェントに常時適用する共通指示です。
- [docs/AI_DEVELOPMENT.md](docs/AI_DEVELOPMENT.md): 該当する作業で必要な節だけ参照する詳細方針です。
- [CLAUDE.md](CLAUDE.md): Claude Code 用のアダプターで、`AGENTS.md` を読み込みます。

## ライセンス

GPL-2.0-or-later ([LICENSE](LICENSE))。Richard Halkyard による `angle-sensor.py` の派生物です。
