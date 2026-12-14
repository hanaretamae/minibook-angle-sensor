# Development guide

## Verification

Run this command from the repository root.

```sh
nix flake check
```

The `checks` attribute in [`flake.nix`](../flake.nix) defines the following checks.

- `package` builds the daemon and runs `cargo test`. Tests cover state detection, argument parsing, sysfs and udev access, and SSDT generation.
- `clippy` runs `cargo clippy --all-targets --offline -- -D warnings`.
- `rustfmt` runs `cargo fmt --check`.
- `deny` checks dependency licenses, bans, and sources against [`deny.toml`](../deny.toml).
- `ssdt` recompiles [`acpi/ltsm.asl`](../acpi/ltsm.asl) with `iasl` and compares the table bodies after the 36-byte headers with those in the test fixtures `acpi/ltsm{0,1}.aml`.
- `nixfmt` checks formatting of the Nix files.

Checking for known vulnerabilities requires downloading the RustSec advisory database. This check runs separately from `nix flake check`. Run it in the development shell.

```sh
cargo audit
```

## Development shell

```sh
nix develop
```

The shell provides Cargo, Clippy, rustfmt, rust-analyzer, cargo-audit, and cargo-deny.

## Source layout

- [`src/tablet.rs`](../src/tablet.rs) calculates the hinge angle and determines the state independently of the hardware.
- [`src/device.rs`](../src/device.rs) reads sysfs, procfs, and the udev database and writes to sysfs.
- [`src/acpi.rs`](../src/acpi.rs) generates an SSDT that calls LTSM and loads it via `acpi_configfs`. [`acpi/`](../acpi) contains the ASL source and `iasl` output.
- [`src/cli.rs`](../src/cli.rs) parses command-line arguments.
- [`src/main.rs`](../src/main.rs) runs the polling loop, reports state changes, and restores laptop mode on exit.
- [`nix/package.nix`](../nix/package.nix) defines the Nix package and [`nix/module.nix`](../nix/module.nix) defines the NixOS module.
