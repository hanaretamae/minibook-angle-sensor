# ADR 0001: LTSM を acpi_configfs で呼ぶ

- **Status:** 採用 (2026-12-04)

## Context

MiniBook X のファームウェアは、ACPI メソッド `\_SB.ACMK.LTSM (Arg0)` でタブレットモードを切り替える。`LTSM` は EC の `KBCD` (キーボードとタッチパッドの停止)、ACPI NVS の `PB1E`、`VBDS` を更新し、`Notify (HIDD, 0xCC/0xCD)` で `intel-hid` にタブレットモードのイベントを出させる。`PB1E` はサスペンドからの復帰時に `VGBS` が参照する。

上流は、`LTSM` を呼ぶ sysfs 属性を作る外部カーネルモジュール (`chuwi-ltsm-hack`) を使う。外部モジュールはカーネルを更新するたびにビルドし直す必要がある。

## Decision

カーネル同梱の `acpi_configfs` で、module-level code として `LTSM (0 か 1)` を呼ぶだけの SSDT ([`acpi/ltsm.asl`](../../acpi/ltsm.asl)) を読み込み、すぐに取り外す。SSDT は `src/acpi.rs` が組み立てる。

実機 (MiniBook X N150、Linux 7.3.7) で、SSDT の読み込みにより `KBCD` が `00` → `03` → `00` と変わることを確認した。

## Alternatives

- **`chuwi-ltsm-hack` (外部モジュール):** `LTSM` を呼ぶ権限だけを渡せるが、外部モジュールのビルドが要る。`backend = "sysfs"` として残す。
- **eBPF:** BPF から `acpi_evaluate_object` を呼ぶ手段がない。
- **Rust のカーネルモジュール:** ACPI メソッドと sysfs 属性の安全なラッパーがなく、外部モジュールのビルドも残る。
- **`ec_sys` (write_support) で `KBCD` を書き、uinput でイベントを出す:** `PB1E` を更新できない (`STRICT_DEVMEM`) ため、復帰時にファームウェアがキーボードを有効に戻す。EC 全体への書き込みを許すことにもなる。
- **AML デバッガー (`acpidbg`):** `CONFIG_ACPI_DEBUGGER` が無効。
- **WMI:** DSDT に WMI デバイスがない。

## Consequences

- 外部カーネルモジュールが要らなくなる。
- サービスは任意の AML を実行できる立場になる (sysfs 方式では `LTSM` だけ)。`CAP_DAC_OVERRIDE` だけを与え、書き込みを `acpi/table` に絞って緩和する。
- カーネルの lockdown (`LOCKDOWN_ACPI_TABLES`) を有効にすると使えない。その場合は sysfs 方式に戻す。
- 同じ内容のテーブルはカーネルが使い回すため、読み込みを繰り返してもテーブルは 2 つ分しか残らない (実機のログで 2 回目以降に新しいテーブルが登録されないことから判断した)。
