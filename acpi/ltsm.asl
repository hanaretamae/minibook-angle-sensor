/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * acpi_configfs で読み込むと、その場で \_SB.ACMK.LTSM (ARG) を呼ぶ SSDT。
 * ARG は 0 (ラップトップ) か 1 (タブレット)。src/acpi.rs が同じバイト列を組み立てる。
 * ltsm0.aml と ltsm1.aml は、ARG を置き換えて iasl でコンパイルしたもの
 * (flake の checks.ssdt で作り直して比較する)。
 */
DefinitionBlock ("", "SSDT", 2, "ANGSEN", "LTSMARG", 0x00000001)
{
    External (\_SB.ACMK.LTSM, MethodObj)

    // テーブルを読み込んだ時点で実行される (module-level code)
    If (CondRefOf (\_SB.ACMK.LTSM))
    {
        \_SB.ACMK.LTSM (ARG)
    }
}
