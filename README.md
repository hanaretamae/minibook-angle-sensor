# minibook-angle-sensor

English | [日本語](README.ja.md)

This daemon uses the two accelerometers in the Chuwi MiniBook X to calculate the hinge angle and switch tablet mode on or off.
It is a Rust port of `angle-sensor.py` from [bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer).

```sh
nix build          # Build the package (bin/angle-sensor)
nix flake check    # Build, run tests and linters, and check dependency licenses
```

## Documentation

- [Usage](docs/usage.md) covers how detection works, prerequisites, command-line options, the NixOS module, and service permissions.
- [Development](docs/development.md) lists verification commands, explains how to enter the development shell, and maps the source tree.
- [Licensing](docs/license.md) covers the license, changes from upstream, and dependency licenses.
- [Architecture decision records](docs/adr/) explain the design choices behind the daemon.

## AI coding agents

- [AGENTS.md](AGENTS.md) contains the shared instructions for all coding agents.
- [docs/AI_DEVELOPMENT.md](docs/AI_DEVELOPMENT.md) provides detailed guidance by task.
- [CLAUDE.md](CLAUDE.md) loads `AGENTS.md` for Claude Code.

## License

[GPL-2.0-or-later](LICENSE). Derived from `angle-sensor.py` by Richard Halkyard.
