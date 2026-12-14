# Usage

## How it works

1. The daemon periodically reads the IIO accelerometers in the display and base to calculate the hinge angle.
2. It skips detection if the base moves too abruptly or tilts too far. Otherwise, it reports `CLOSED` if the lid is shut. With the lid open, it reports `TABLET` for hinge angles near 0° and `LAPTOP` for other angles.
3. On a state change, the configured backend calls the firmware's `\_SB.ACMK.LTSM` ACPI method with `1` for `TABLET` or `0` for any other state. In tablet mode, the firmware disables the keyboard and touchpad via `KBCD` in the embedded controller (EC). It signals mode changes with `Notify (HIDD, 0xCC/0xCD)`.
4. The daemon switches back to `LAPTOP` on exit.

The NixOS module defaults to configfs. On the command line, specify a backend to call `LTSM`. [ADR 0001](adr/0001-call-ltsm-via-acpi-configfs.md) explains the choice of backend.

| Backend | Command-line option | Requirements |
|---|---|---|
| configfs (NixOS default) | `--ltsm-configfs /sys/kernel/config/acpi/table` | The kernel's `acpi_configfs` module loads an SSDT that calls `LTSM` ([`acpi/ltsm.asl`](../acpi/ltsm.asl)). The daemon immediately unloads it. |
| sysfs | `--tablet-mode-file /sys/bus/acpi/devices/MDA6655:00/chuwi_ltsm_hack` | The upstream `chuwi-ltsm-hack` kernel module |

## Prerequisites

- Use udev rules that register the second accelerometer and set `ACCEL_LOCATION`. See `hack-driver/60-sensor-chuwi.rules` in [bazmonk/minibook-dual-accelerometer](https://github.com/bazmonk/minibook-dual-accelerometer).
- Set `enable_sw_tablet_mode=1` for `intel-hid`.
- For configfs, the kernel must have `CONFIG_ACPI_CONFIGFS` enabled and kernel lockdown disabled.
- For sysfs, install the upstream `hack-driver` (`chuwi-ltsm-hack`).

## Command line

```sh
angle-sensor --ltsm-configfs /sys/kernel/config/acpi/table
angle-sensor --ltsm-configfs /sys/kernel/config/acpi/table --reset   # Restore laptop mode and exit
angle-sensor --help
```

The daemon accepts the Python version's arguments and invokes the trigger command as `command OLD_STATE NEW_STATE`.

## NixOS

```nix
{
  inputs.minibook-angle-sensor = {
    url = "github:hanaretamae/minibook-angle-sensor";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, minibook-angle-sensor, ... }: {
    nixosConfigurations.minibook = nixpkgs.lib.nixosSystem {
      modules = [
        minibook-angle-sensor.nixosModules.default
        { services.minibook-angle-sensor.enable = true; }
      ];
    };
  };
}
```

See [`nix/module.nix`](../nix/module.nix) for all options. Set `backend` to `configfs` (the default) or `sysfs`. By default, the module builds `package` with the system's nixpkgs (`pkgs`). The package is also available through `packages.x86_64-linux.default` and `overlays.default`.

### Service permissions and lifecycle

- The daemon runs as a dedicated system user, `angle-sensor`.
- With configfs, the daemon has only `CAP_DAC_OVERRIDE` so it can create entries in the root-owned `acpi/table` directory. The service can write only to `configfsDir`. The rest of `/sys` and all of `/proc/sys` are read-only. The system loads `acpi_configfs` at boot.
- With sysfs, a pre-start step changes the group of the `chuwi_ltsm_hack` attribute to `angle-sensor` and grants the group write access. The daemon runs without privileges.
- The service starts at boot and on `nixos-rebuild switch`. If startup fails because the accelerometers have yet to register, systemd retries every two seconds indefinitely.
- Even after a crash or `SIGKILL`, `ExecStopPost` runs `angle-sensor --reset` as root to restore laptop mode.
- The systemd sandbox blocks access to the network, physical devices, home directories, and privileged system calls.
