# License and changes from upstream

This program is licensed under GPL-2.0-or-later. See [`LICENSE`](../LICENSE) for the full text.

It derives from `angle-sensor.py` by Richard Halkyard ([bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer), copyright 2024, GPL-2.0-or-later). The source files derived from the original retain its copyright notice and SPDX license identifier in their headers.

## Changes from upstream (December 2026, hanaretamae)

This section records the changes and their date in accordance with section 2(a) of GPLv2.

- Rewrote the program in Rust, removing the NumPy and pyudev dependencies. The daemon reads udev properties from `/run/udev/data`.
- Added `--tablet-mode-file` to write directly to sysfs. Trigger commands remain supported.
- Added `--ltsm-configfs` to call LTSM by loading an SSDT via `acpi_configfs`, and `--reset` to restore laptop mode and exit ([ADR 0001](adr/0001-call-ltsm-via-acpi-configfs.md)).
- Kept the accelerometer and lid switch files open between readings. The daemon reads `in_accel_scale` once at startup.
- Made the daemon log errors and keep running if it cannot execute the trigger command.
- Added a startup error for out-of-range `--interval` values.
- Preserved the detection logic, including thresholds, hysteresis, and the checks that skip readings when jerk or tilt is too high.

## Dependency licenses

The Linux dependencies (`signal-hook`, `signal-hook-registry`, `libc`, and `errno`) are dual-licensed under MIT OR Apache-2.0. The MIT option allows use with GPL-2.0-or-later. The `deny` check in `nix flake check` verifies dependency licenses against [`deny.toml`](../deny.toml).
