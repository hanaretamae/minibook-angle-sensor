// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright 2024 Richard Halkyard <rhalkyard@gmail.com>
// Copyright 2026 hanaretamae
//
// 2 つの加速度計からヒンジ角を求め、タブレットモードを判定する。
// angle-sensor.py の判定処理を移植したもの。ハードウェアに触れないので単体で検査できる。

use std::fmt;

pub type Vec3 = [f64; 3];
pub type Matrix3 = [[f64; 3]; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabletState {
    Unknown,
    Closed,
    Laptop,
    Tablet,
}

impl TabletState {
    /// トリガーコマンドに渡す名前 (Python 版と同じ)
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Closed => "CLOSED",
            Self::Laptop => "LAPTOP",
            Self::Tablet => "TABLET",
        }
    }
}

impl fmt::Display for TabletState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// udev 形式の mount matrix ("1,0,0;0,1,0;0,0,1") を読む
pub fn parse_mount_matrix(s: &str) -> Result<Matrix3, String> {
    let rows: Vec<&str> = s.trim().split(';').collect();
    if rows.len() != 3 {
        return Err(format!("mount matrix の行が 3 つではありません: {s:?}"));
    }
    let mut m = [[0.0; 3]; 3];
    for (i, row) in rows.iter().enumerate() {
        let cols: Vec<&str> = row.split(',').collect();
        if cols.len() != 3 {
            return Err(format!("mount matrix の列が 3 つではありません: {s:?}"));
        }
        for (j, col) in cols.iter().enumerate() {
            m[i][j] = col
                .trim()
                .parse::<f64>()
                .map_err(|e| format!("mount matrix の値 {col:?} を読めません: {e}"))?;
        }
    }
    Ok(m)
}

/// 行ベクトルに右から行列を掛ける (numpy の `vec @ matrix`)
pub fn transform(v: Vec3, m: &Matrix3) -> Vec3 {
    let mut out = [0.0; 3];
    for (j, o) in out.iter_mut().enumerate() {
        *o = (0..3).map(|i| v[i] * m[i][j]).sum();
    }
    out
}

pub fn magnitude(v: Vec3) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// 角度 theta が target の ±tolerance 度以内にあるか (360 度で折り返す)
pub fn angle_within(theta: f64, target: f64, tolerance: f64) -> bool {
    let delta = (theta - target).abs();
    delta.min(360.0 - delta) <= tolerance
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// タブレットモードに入るヒンジ角のしきい値 (度)
    pub threshold: f64,
    /// タブレットモードから出るときに足すヒステリシス (度)
    pub hysteresis: f64,
    /// 本体が水平から傾いているときに判定を止めるしきい値 (度)
    pub tilt_threshold: f64,
    /// 本体の加速度の変化率がこれを超えたら判定を止める (m/s^3)
    pub jerk_threshold: f64,
}

/// 1 回の計測で求めた値 (デバッグ表示用)
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub display: Vec3,
    pub base: Vec3,
    pub jerk: Vec3,
    pub display_angle: f64,
    pub base_angle: f64,
    pub base_tilt: f64,
    pub hinge_angle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 揺れが大きく判定を見送った
    TooMuchJerk,
    /// 本体の傾きが大きく判定を見送った
    TooMuchTilt,
    /// 判定した状態
    Evaluated(TabletState),
}

pub struct Tracker {
    params: Params,
    state: TabletState,
    last_base: Option<Vec3>,
}

impl Tracker {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            state: TabletState::Unknown,
            last_base: None,
        }
    }

    #[cfg(test)]
    pub fn state(&self) -> TabletState {
        self.state
    }

    /// 計測値から状態を判定する。状態は変えない。
    ///
    /// `elapsed` は前回の計測からの秒数。初回は `None`。
    /// `lid_closed` は判定に進んだときだけ呼ぶ (Python 版と同じ順序)。
    pub fn observe(
        &mut self,
        display: Vec3,
        base: Vec3,
        elapsed: Option<f64>,
        lid_closed: impl FnOnce() -> bool,
    ) -> (Reading, Outcome) {
        let jerk = match (self.last_base, elapsed) {
            (Some(last), Some(dt)) if dt > 0.0 => [0, 1, 2].map(|i| (last[i] - base[i]) / dt),
            _ => [0.0; 3],
        };
        self.last_base = Some(base);

        let display_angle = display[1].atan2(display[2]).to_degrees();
        let base_angle = base[1].atan2(base[2]).to_degrees();
        let reading = Reading {
            display,
            base,
            jerk,
            display_angle,
            base_angle,
            base_tilt: base[0].atan2(base[2]).to_degrees(),
            hinge_angle: base_angle - display_angle,
        };

        let p = &self.params;
        let outcome = if magnitude(jerk) > p.jerk_threshold {
            Outcome::TooMuchJerk
        } else if !(angle_within(reading.base_tilt, 180.0, p.tilt_threshold)
            || angle_within(reading.base_tilt, 0.0, p.tilt_threshold))
        {
            Outcome::TooMuchTilt
        } else {
            Outcome::Evaluated(self.evaluate(reading.hinge_angle, lid_closed()))
        };
        (reading, outcome)
    }

    fn evaluate(&self, hinge_angle: f64, lid_closed: bool) -> TabletState {
        if lid_closed {
            return TabletState::Closed;
        }
        let tolerance = if self.state == TabletState::Tablet {
            self.params.threshold + self.params.hysteresis
        } else {
            self.params.threshold
        };
        if angle_within(hinge_angle, 0.0, tolerance) {
            TabletState::Tablet
        } else {
            TabletState::Laptop
        }
    }

    /// 状態を更新する。変わったときは (旧, 新) を返す。
    pub fn update(&mut self, state: TabletState) -> Option<(TabletState, TabletState)> {
        if self.state == state {
            return None;
        }
        let old = self.state;
        self.state = state;
        Some((old, state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: f64 = 9.8;
    const PARAMS: Params = Params {
        threshold: 45.0,
        hysteresis: 20.0,
        tilt_threshold: 20.0,
        jerk_threshold: 6.0,
    };

    /// 水平な本体の重力ベクトル (z 軸方向)
    const BASE_FLAT: Vec3 = [0.0, 0.0, G];

    /// y-z 平面で角度 deg (度) を向く重力ベクトル
    fn yz(deg: f64) -> Vec3 {
        let r = deg.to_radians();
        [0.0, G * r.sin(), G * r.cos()]
    }

    fn evaluated(t: &mut Tracker, display: Vec3, base: Vec3) -> Outcome {
        t.observe(display, base, None, || false).1
    }

    #[test]
    fn angle_within_wraps_around_360() {
        assert!(angle_within(350.0, 0.0, 15.0));
        assert!(angle_within(-350.0, 0.0, 15.0));
        assert!(angle_within(170.0, -175.0, 20.0));
        assert!(!angle_within(30.0, 0.0, 15.0));
        assert!(angle_within(15.0, 0.0, 15.0));
    }

    #[test]
    fn parses_mount_matrix() {
        assert_eq!(
            parse_mount_matrix("0,-1,0;1,0,0;0,0,1").unwrap(),
            [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
        );
        assert!(parse_mount_matrix("1,0,0;0,1,0").is_err());
        assert!(parse_mount_matrix("1,0;0,1,0;0,0,1").is_err());
        assert!(parse_mount_matrix("1,0,x;0,1,0;0,0,1").is_err());
    }

    #[test]
    fn transform_multiplies_row_vector_from_left() {
        // [1,2,3] @ [[0,-1,0],[1,0,0],[0,0,1]] = [2,-1,3]
        let m = parse_mount_matrix("0,-1,0;1,0,0;0,0,1").unwrap();
        assert_eq!(transform([1.0, 2.0, 3.0], &m), [2.0, -1.0, 3.0]);
    }

    #[test]
    fn same_direction_is_tablet_and_opened_is_laptop() {
        let mut t = Tracker::new(PARAMS);
        // 画面を本体の裏に折り返すと両方のベクトルが同じ向きになる
        assert_eq!(
            evaluated(&mut t, BASE_FLAT, BASE_FLAT),
            Outcome::Evaluated(TabletState::Tablet)
        );
        // 画面を 110 度開いた状態
        assert_eq!(
            evaluated(&mut t, yz(110.0), BASE_FLAT),
            Outcome::Evaluated(TabletState::Laptop)
        );
    }

    #[test]
    fn hysteresis_applies_only_when_leaving_tablet() {
        let mut t = Tracker::new(PARAMS);
        // ヒンジ角 -55 度 (threshold 45 < 55 < 45 + 20)
        let display = yz(55.0);
        assert_eq!(
            evaluated(&mut t, display, BASE_FLAT),
            Outcome::Evaluated(TabletState::Laptop)
        );
        t.update(TabletState::Tablet);
        assert_eq!(
            evaluated(&mut t, display, BASE_FLAT),
            Outcome::Evaluated(TabletState::Tablet)
        );
        // threshold + hysteresis を超えると抜ける
        assert_eq!(
            evaluated(&mut t, yz(70.0), BASE_FLAT),
            Outcome::Evaluated(TabletState::Laptop)
        );
    }

    #[test]
    fn closed_lid_wins_over_angle() {
        let mut t = Tracker::new(PARAMS);
        let (_, outcome) = t.observe(BASE_FLAT, BASE_FLAT, None, || true);
        assert_eq!(outcome, Outcome::Evaluated(TabletState::Closed));
    }

    #[test]
    fn tilted_base_skips_evaluation_without_reading_lid() {
        let mut t = Tracker::new(PARAMS);
        let r = 30f64.to_radians();
        let tilted = [G * r.sin(), 0.0, G * r.cos()];
        let (reading, outcome) = t.observe(BASE_FLAT, tilted, None, || {
            panic!("傾きで見送るときは蓋の状態を読まない")
        });
        assert!((reading.base_tilt - 30.0).abs() < 1e-9);
        assert_eq!(outcome, Outcome::TooMuchTilt);
        // 裏返し (tilt 180 度付近) は判定する
        let upside_down = [0.0, 0.0, -G];
        assert!(matches!(
            evaluated(&mut t, upside_down, upside_down),
            Outcome::Evaluated(_)
        ));
    }

    #[test]
    fn jerk_uses_elapsed_time_and_skips_evaluation() {
        let mut t = Tracker::new(PARAMS);
        // 初回は前回値がないので揺れは 0
        let (r, _) = t.observe(BASE_FLAT, BASE_FLAT, Some(0.5), || false);
        assert_eq!(r.jerk, [0.0; 3]);
        // 0.5 秒で y 方向に 2 m/s^2 変化 → 4 m/s^3 (しきい値 6 未満)
        let (r, outcome) = t.observe(BASE_FLAT, [0.0, 2.0, G], Some(0.5), || false);
        assert!((magnitude(r.jerk) - 4.0).abs() < 1e-9);
        assert!(matches!(outcome, Outcome::Evaluated(_)));
        // 0.25 秒で 2 m/s^2 戻る → 8 m/s^3
        let (_, outcome) = t.observe(BASE_FLAT, BASE_FLAT, Some(0.25), || false);
        assert_eq!(outcome, Outcome::TooMuchJerk);
    }

    #[test]
    fn update_reports_only_changes() {
        let mut t = Tracker::new(PARAMS);
        assert_eq!(
            t.update(TabletState::Laptop),
            Some((TabletState::Unknown, TabletState::Laptop))
        );
        assert_eq!(t.update(TabletState::Laptop), None);
        assert_eq!(t.state(), TabletState::Laptop);
    }
}
