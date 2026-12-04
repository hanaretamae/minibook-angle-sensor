// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2026 hanaretamae
//
// acpi_configfs で SSDT を読み込み、ファームウェアの \_SB.ACMK.LTSM を呼ぶ。
//
// SSDT の module-level code はテーブルの読み込み時に実行されるので、
// LTSM (0 か 1) を呼ぶだけのテーブルを読み込み、すぐに取り外す。
// テーブルの ASL は acpi/ltsm.asl にある。

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const HEADER_LEN: usize = 36;
const ACPI_DEVICES: &str = "/sys/bus/acpi/devices";
/// LTSM を持つデバイスの ACPI パス (sysfs の path 属性の表記)
const LTSM_DEVICE: &str = "\\_SB_.ACMK";
const OEM_ID: &[u8; 6] = b"ANGSEN";
const COMPILER_ID: &[u8; 4] = b"RUST";

/// acpi/ltsm.asl を iasl でコンパイルした本体 (ヘッダーの後ろ)。最後の 1 バイトが引数。
///
/// ```text
/// If (Zero) { External (\_SB.ACMK.LTSM, MethodObj, 1 引数) }   // iasl が出力する External
/// If (CondRefOf (\_SB.ACMK.LTSM)) { \_SB.ACMK.LTSM (ARG) }
/// ```
const BODY_WITHOUT_ARG: [u8; 56] = [
    0xa0, 0x14, 0x00, 0x15, 0x5c, 0x2f, 0x03, b'_', b'S', b'B', b'_', b'A', b'C', b'M', b'K', b'L',
    b'T', b'S', b'M', 0x08, 0x01, 0xa0, 0x23, 0x5b, 0x12, 0x5c, 0x2f, 0x03, b'_', b'S', b'B', b'_',
    b'A', b'C', b'M', b'K', b'L', b'T', b'S', b'M', 0x00, 0x5c, 0x2f, 0x03, b'_', b'S', b'B', b'_',
    b'A', b'C', b'M', b'K', b'L', b'T', b'S', b'M',
];

/// LTSM (tablet) を呼ぶ SSDT のバイト列を作る
pub fn ltsm_table(tablet: bool) -> Vec<u8> {
    let len = HEADER_LEN + BODY_WITHOUT_ARG.len() + 1;
    let mut t = Vec::with_capacity(len);
    t.extend_from_slice(b"SSDT");
    t.extend_from_slice(&u32::try_from(len).unwrap().to_le_bytes());
    t.push(2); // revision
    t.push(0); // checksum (後で埋める)
    t.extend_from_slice(OEM_ID);
    t.extend_from_slice(if tablet {
        b"LTSM1\0\0\0"
    } else {
        b"LTSM0\0\0\0"
    });
    t.extend_from_slice(&1u32.to_le_bytes()); // OEM revision
    t.extend_from_slice(COMPILER_ID);
    t.extend_from_slice(&1u32.to_le_bytes()); // compiler revision
    t.extend_from_slice(&BODY_WITHOUT_ARG);
    t.push(u8::from(tablet)); // ZeroOp か OneOp
    // 全バイトの和が 0 (mod 256) になるようにする
    t[9] = t.iter().fold(0u8, |a, b| a.wrapping_add(*b)).wrapping_neg();
    t
}

/// configfs の acpi/table に SSDT を読み込んで LTSM を呼ぶ
pub struct LtsmConfigfs {
    item: PathBuf,
}

impl LtsmConfigfs {
    pub fn new(dir: &Path) -> Self {
        Self {
            item: dir.join("angle-sensor"),
        }
    }

    pub fn dir(&self) -> &Path {
        self.item.parent().unwrap_or(&self.item)
    }

    /// 前回の異常終了で残った項目を消す
    fn remove_item(&self) -> Result<(), String> {
        match fs::remove_dir(&self.item) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{} を消せません: {e}", self.item.display())),
        }
    }

    pub fn call(&self, tablet: bool) -> Result<(), String> {
        self.remove_item()?;
        fs::create_dir(&self.item).map_err(|e| {
            let hint = if e.kind() == ErrorKind::NotFound {
                " (acpi_configfs が読み込まれているか確認してください)"
            } else {
                ""
            };
            format!("{} を作れません{hint}: {e}", self.item.display())
        })?;
        let result = self.load(&ltsm_table(tablet));
        // 成否にかかわらずテーブルを外す (読み込めていれば LTSM は実行済み)
        let removed = self.remove_item();
        result.and(removed)
    }

    /// SSDT は LTSM がなければ何もせずに読み込まれ、失敗として分からないので、
    /// 先に LTSM を持つデバイス (\_SB_.ACMK) があるかを確かめる
    pub fn check_device() -> Result<(), String> {
        if has_device(Path::new(ACPI_DEVICES), LTSM_DEVICE) {
            Ok(())
        } else {
            Err(format!(
                "ACPI デバイス {LTSM_DEVICE} が見つかりません (Chuwi MiniBook X ではない?)"
            ))
        }
    }

    fn load(&self, table: &[u8]) -> Result<(), String> {
        let aml = self.item.join("aml");
        // configfs のバイナリ属性は close したときにまとめて処理される。
        // close のエラーは std では受け取れないので、後で length を読んで確かめる。
        OpenOptions::new()
            .write(true)
            .open(&aml)
            .and_then(|mut f| f.write_all(table))
            .map_err(|e| format!("{} に書けません: {e}", aml.display()))?;
        let length = self.item.join("length");
        match fs::read_to_string(&length) {
            Ok(s) if s.trim() == table.len().to_string() => Ok(()),
            Ok(s) => Err(format!("SSDT の長さが合いません: {}", s.trim())),
            Err(e) => Err(format!(
                "SSDT を読み込めませんでした (カーネルログを確認してください): {e}"
            )),
        }
    }
}

/// acpi_devices の下に、path 属性が path のデバイスがあるか
fn has_device(acpi_devices: &Path, path: &str) -> bool {
    let Ok(entries) = fs::read_dir(acpi_devices) else {
        return false;
    };
    entries
        .filter_map(Result::ok)
        .any(|e| fs::read_to_string(e.path().join("path")).is_ok_and(|p| p.trim() == path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IASL_LTSM0: &[u8] = include_bytes!("../acpi/ltsm0.aml");
    const IASL_LTSM1: &[u8] = include_bytes!("../acpi/ltsm1.aml");

    fn checksum(t: &[u8]) -> u8 {
        t.iter().fold(0u8, |a, b| a.wrapping_add(*b))
    }

    #[test]
    fn matches_iasl_output_except_compiler_fields() {
        for (tablet, iasl) in [(false, IASL_LTSM0), (true, IASL_LTSM1)] {
            let t = ltsm_table(tablet);
            assert_eq!(t.len(), iasl.len());
            assert_eq!(checksum(iasl), 0, "iasl の出力のチェックサム");
            assert_eq!(checksum(&t), 0, "生成したテーブルのチェックサム");
            // signature, length, revision
            assert_eq!(t[..9], iasl[..9]);
            // OEM ID, OEM table ID, OEM revision
            assert_eq!(t[10..28], iasl[10..28]);
            // 本体 (compiler ID と revision の後ろ)
            assert_eq!(t[HEADER_LEN..], iasl[HEADER_LEN..]);
        }
    }

    #[test]
    fn last_byte_is_the_argument() {
        assert_eq!(*ltsm_table(false).last().unwrap(), 0x00);
        assert_eq!(*ltsm_table(true).last().unwrap(), 0x01);
    }

    /// configfs の代わりの一時ディレクトリ
    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!(
            "angle-sensor-acpi-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn finds_the_ltsm_device_by_acpi_path() {
        let dir = temp_dir();
        fs::create_dir_all(dir.join("PNP0C0D:00")).unwrap();
        fs::write(dir.join("PNP0C0D:00/path"), "\\_SB_.PC00.LPCB.H_EC.LID0\n").unwrap();
        assert!(!has_device(&dir, LTSM_DEVICE));
        fs::create_dir_all(dir.join("MDA6655:00")).unwrap();
        fs::write(dir.join("MDA6655:00/path"), "\\_SB_.ACMK\n").unwrap();
        assert!(has_device(&dir, LTSM_DEVICE));
        assert!(!has_device(&dir.join("missing"), LTSM_DEVICE));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_configfs_is_an_error() {
        let dir = temp_dir();
        let c = LtsmConfigfs::new(&dir.join("missing"));
        let e = c.call(true).unwrap_err();
        assert!(e.contains("acpi_configfs"), "{e}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unloaded_table_is_reported_and_item_is_removed() {
        // 通常のディレクトリでは aml を作れないので書き込みに失敗し、項目は消える
        let dir = temp_dir();
        let c = LtsmConfigfs::new(&dir);
        assert!(c.call(false).is_err());
        assert!(!dir.join("angle-sensor").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
