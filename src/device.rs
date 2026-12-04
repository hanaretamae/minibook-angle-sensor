// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2024 Richard Halkyard <rhalkyard@gmail.com>
// Copyright 2026 hanaretamae
//
// sysfs の IIO 加速度計と procfs の蓋スイッチを読み、sysfs に状態を書く。
//
// 計測のたびに open/close しないよう、ファイルは開いたままにして先頭から
// pread で読み直す (sysfs と procfs は位置 0 から読むと値を作り直す)。
// udev のプロパティ (ACCEL_LOCATION, ACCEL_MOUNT_MATRIX) は libudev を使わず、
// udev のデータベース /run/udev/data/c<major>:<minor> の E: 行から読む。

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use crate::tablet::{Matrix3, Vec3, parse_mount_matrix, transform};

const IIO_DEVICES: &str = "/sys/bus/iio/devices";
const UDEV_DATA: &str = "/run/udev/data";

/// 開いたままのファイル。読むたびに先頭から読み直す。
struct Attr {
    path: PathBuf,
    file: File,
}

impl Attr {
    fn open(path: PathBuf) -> Result<Self, String> {
        let file =
            File::open(&path).map_err(|e| format!("{} を開けません: {e}", path.display()))?;
        Ok(Self { path, file })
    }

    /// 先頭から読み、前後の空白を除いた文字列を返す
    fn read<'a>(&self, buf: &'a mut [u8; 64]) -> Result<&'a str, String> {
        let n = self
            .file
            .read_at(buf, 0)
            .map_err(|e| format!("{} を読めません: {e}", self.path.display()))?;
        std::str::from_utf8(&buf[..n])
            .map(str::trim)
            .map_err(|_| format!("{} の内容が UTF-8 ではありません", self.path.display()))
    }

    fn parse<T: std::str::FromStr>(&self) -> Result<T, String>
    where
        T::Err: std::fmt::Display,
    {
        let mut buf = [0; 64];
        let s = self.read(&mut buf)?;
        s.parse()
            .map_err(|e| format!("{} の値 {s:?} を読めません: {e}", self.path.display()))
    }
}

/// デバイスの udev プロパティ (E: 行) を読む。データベースがなければ None。
fn udev_property(udev_data: &Path, sys_path: &Path, key: &str) -> Option<String> {
    let dev = fs::read_to_string(sys_path.join("dev")).ok()?;
    let db = fs::read_to_string(udev_data.join(format!("c{}", dev.trim()))).ok()?;
    let prefix = format!("E:{key}=");
    db.lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .map(str::to_owned)
}

/// ACCEL_LOCATION が location の IIO デバイスを名前順に返す
fn find_by_location(iio_devices: &Path, udev_data: &Path, location: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(iio_devices) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| udev_property(udev_data, p, "ACCEL_LOCATION").as_deref() == Some(location))
        .collect();
    found.sort();
    found
}

/// /dev/iio:deviceN を sysfs のパスに直す。それ以外は sysfs のパスとして扱う。
fn resolve_path(iio_devices: &Path, path: &str) -> PathBuf {
    match path.strip_prefix("/dev/") {
        Some(name) => iio_devices.join(name),
        None => PathBuf::from(path),
    }
}

pub struct Accel {
    sys_path: PathBuf,
    transform: Option<Matrix3>,
    /// in_accel_scale は計測中に変わらないので開いたときに 1 回だけ読む
    scale: f64,
    raw: [Attr; 3],
}

impl Accel {
    pub fn open(
        location: &str,
        path: Option<&str>,
        transform: Option<Matrix3>,
    ) -> Result<Self, String> {
        Self::open_in(
            Path::new(IIO_DEVICES),
            Path::new(UDEV_DATA),
            location,
            path,
            transform,
        )
    }

    fn open_in(
        iio_devices: &Path,
        udev_data: &Path,
        location: &str,
        path: Option<&str>,
        transform: Option<Matrix3>,
    ) -> Result<Self, String> {
        let sys_path = match path {
            Some(p) => resolve_path(iio_devices, p),
            None => {
                let found = find_by_location(iio_devices, udev_data, location);
                if found.len() > 1 {
                    warn!(
                        "ACCEL_LOCATION={location} の加速度計が {} 個あります: {found:?}。最初のものを使います。",
                        found.len()
                    );
                }
                found.into_iter().next().ok_or_else(|| {
                    format!("udev に ACCEL_LOCATION={location} の加速度計が見つかりません")
                })?
            }
        };
        let sys_path = sys_path
            .canonicalize()
            .map_err(|e| format!("{} を開けません: {e}", sys_path.display()))?;

        let transform = match transform {
            Some(m) => Some(m),
            None => udev_property(udev_data, &sys_path, "ACCEL_MOUNT_MATRIX")
                .map(|s| parse_mount_matrix(&s))
                .transpose()?,
        };
        let scale = Attr::open(sys_path.join("in_accel_scale"))?.parse::<f64>()?;
        let [x, y, z] = ["x", "y", "z"].map(|a| sys_path.join(format!("in_accel_{a}_raw")));
        Ok(Self {
            raw: [Attr::open(x)?, Attr::open(y)?, Attr::open(z)?],
            sys_path,
            transform,
            scale,
        })
    }

    pub fn sys_path(&self) -> &Path {
        &self.sys_path
    }

    pub fn transform(&self) -> Option<&Matrix3> {
        self.transform.as_ref()
    }

    /// 加速度 (m/s^2) を読み、変換行列を掛けて返す
    pub fn read(&self) -> Result<Vec3, String> {
        let mut v = [0.0; 3];
        for (attr, out) in self.raw.iter().zip(&mut v) {
            *out = f64::from(attr.parse::<i32>()?) * self.scale;
        }
        Ok(match &self.transform {
            Some(m) => transform(v, m),
            None => v,
        })
    }
}

pub struct LidSwitch {
    state: Attr,
}

impl LidSwitch {
    pub fn open(dir: &Path) -> Result<Self, String> {
        Ok(Self {
            state: Attr::open(dir.join("state"))?,
        })
    }

    /// procfs の "state:      closed" を読む
    pub fn is_closed(&self) -> Result<bool, String> {
        let mut buf = [0; 64];
        let s = self.state.read(&mut buf)?;
        let state = s
            .strip_prefix("state:")
            .map(str::trim)
            .ok_or_else(|| format!("{} の内容 {s:?} を読めません", self.state.path.display()))?;
        Ok(state == "closed")
    }
}

/// sysfs の書き込み専用ファイルに 0 か 1 を書く (chuwi_ltsm_hack など)
pub struct TabletModeFile {
    path: PathBuf,
}

impl TabletModeFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, tablet: bool) -> Result<(), String> {
        // 書き込み専用の属性なので書き込みだけで開く。ファイルは作らない。
        OpenOptions::new()
            .write(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(if tablet { b"1" } else { b"0" }))
            .map_err(|e| format!("{} に書けません: {e}", self.path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// テストごとの一時ディレクトリ (終了時に消す)
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "angle-sensor-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }

        /// ファイルを置き換えずに中身を書き換える (開いたままの fd から見えるように)
        fn write(&self, rel: &str, content: &str) {
            let p = self.0.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// sysfs と udev データベースを模した加速度計を作る
    fn fake_accel(t: &TempDir, name: &str, minor: u32, udev: &str, raw: [i64; 3]) {
        t.write(&format!("iio/{name}/dev"), &format!("235:{minor}\n"));
        t.write(&format!("iio/{name}/in_accel_scale"), "0.009582\n");
        for (axis, v) in ["x", "y", "z"].iter().zip(raw) {
            t.write(
                &format!("iio/{name}/in_accel_{axis}_raw"),
                &format!("{v}\n"),
            );
        }
        t.write(&format!("udev/c235:{minor}"), udev);
    }

    fn open(t: &TempDir, location: &str, path: Option<&str>) -> Result<Accel, String> {
        Accel::open_in(&t.0.join("iio"), &t.0.join("udev"), location, path, None)
    }

    fn assert_vec_eq(v: Vec3, expect: Vec3) {
        for i in 0..3 {
            assert!((v[i] - expect[i]).abs() < 1e-9, "{v:?} != {expect:?}");
        }
    }

    #[test]
    fn finds_accelerometers_by_udev_location_and_applies_mount_matrix() {
        let t = TempDir::new();
        fake_accel(
            &t,
            "iio:device0",
            0,
            "I:123\nE:ACCEL_LOCATION=display\nE:ACCEL_MOUNT_MATRIX=0,-1,0;1,0,0;0,0,1\nG:x\n",
            [100, 200, 1000],
        );
        fake_accel(
            &t,
            "iio:device1",
            1,
            "E:ACCEL_LOCATION=base\n",
            [0, 0, -1000],
        );

        let display = open(&t, "display", None).unwrap();
        assert!(display.sys_path().ends_with("iio:device0"));
        // [x,y,z] @ [[0,-1,0],[1,0,0],[0,0,1]] = [y,-x,z]
        assert_vec_eq(
            display.read().unwrap(),
            [200.0 * 0.009582, -100.0 * 0.009582, 1000.0 * 0.009582],
        );

        let base = open(&t, "base", None).unwrap();
        assert!(base.sys_path().ends_with("iio:device1"));
        assert!(base.transform().is_none());
        assert_vec_eq(base.read().unwrap(), [0.0, 0.0, -9.582]);
    }

    #[test]
    fn rereads_values_through_open_files() {
        let t = TempDir::new();
        fake_accel(
            &t,
            "iio:device0",
            0,
            "E:ACCEL_LOCATION=base\n",
            [0, 0, 1000],
        );
        let a = open(&t, "base", None).unwrap();
        assert_vec_eq(a.read().unwrap(), [0.0, 0.0, 9.582]);
        t.write("iio/iio:device0/in_accel_z_raw", "-500\n");
        assert_vec_eq(a.read().unwrap(), [0.0, 0.0, -500.0 * 0.009582]);
    }

    #[test]
    fn explicit_dev_path_and_transform_take_precedence() {
        let t = TempDir::new();
        fake_accel(
            &t,
            "iio:device3",
            3,
            "E:ACCEL_MOUNT_MATRIX=0,-1,0;1,0,0;0,0,1\n",
            [1, 2, 3],
        );
        let identity = parse_mount_matrix("1,0,0;0,1,0;0,0,1").unwrap();
        let a = Accel::open_in(
            &t.0.join("iio"),
            &t.0.join("udev"),
            "base",
            Some("/dev/iio:device3"),
            Some(identity),
        )
        .unwrap();
        assert!(a.sys_path().ends_with("iio:device3"));
        assert_eq!(a.transform(), Some(&identity));
    }

    #[test]
    fn missing_location_or_bad_values_are_errors() {
        let t = TempDir::new();
        fake_accel(
            &t,
            "iio:device0",
            0,
            "E:ACCEL_LOCATION=display\n",
            [1, 2, 3],
        );
        assert!(open(&t, "base", None).is_err());
        assert!(open(&t, "base", Some("/dev/iio:device9")).is_err());

        t.write("iio/iio:device0/in_accel_x_raw", "garbage\n");
        assert!(open(&t, "display", None).unwrap().read().is_err());

        t.write("iio/iio:device0/in_accel_scale", "x\n");
        assert!(open(&t, "display", None).is_err());
    }

    #[test]
    fn reads_lid_state() {
        let t = TempDir::new();
        t.write("LID0/state", "state:      open\n");
        let lid = LidSwitch::open(&t.0.join("LID0")).unwrap();
        assert!(!lid.is_closed().unwrap());
        t.write("LID0/state", "state:      closed\n");
        assert!(lid.is_closed().unwrap());
        t.write("LID0/state", "nonsense\n");
        assert!(lid.is_closed().is_err());
        assert!(LidSwitch::open(&t.0.join("LID9")).is_err());
    }

    #[test]
    fn writes_tablet_mode_without_creating_the_file() {
        let t = TempDir::new();
        t.write("attr", "");
        let f = TabletModeFile::new(t.0.join("attr"));
        f.write(true).unwrap();
        assert_eq!(fs::read(t.0.join("attr")).unwrap(), b"1");
        f.write(false).unwrap();
        assert_eq!(fs::read(t.0.join("attr")).unwrap(), b"0");
        assert!(
            TabletModeFile::new(t.0.join("missing"))
                .write(true)
                .is_err()
        );
        assert!(!t.0.join("missing").exists());
    }
}
