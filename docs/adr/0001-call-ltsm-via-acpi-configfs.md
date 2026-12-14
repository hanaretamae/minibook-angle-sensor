# ADR 0001 — Call LTSM via acpi_configfs

- **Status** — Accepted (2026-12-04)

## Context

The MiniBook X firmware switches tablet mode through the ACPI method `\_SB.ACMK.LTSM (Arg0)`. `LTSM` updates `KBCD` in the embedded controller (EC) to disable the keyboard and touchpad in tablet mode. It also updates `PB1E` in ACPI NVS and `VBDS`, then uses `Notify (HIDD, 0xCC/0xCD)` to make `intel-hid` emit a tablet mode event. On resume from suspend, `VGBS` reads `PB1E`.

Upstream uses an out-of-tree kernel module (`chuwi-ltsm-hack`) to expose a sysfs attribute that calls `LTSM`. Each kernel update requires rebuilding the module.

## Decision

Use the kernel's `acpi_configfs` module to load an SSDT whose module-level code simply calls `LTSM` with `0` or `1`, then immediately unload the table. `src/acpi.rs` assembles the SSDT shown in [`acpi/ltsm.asl`](../../acpi/ltsm.asl).

On a MiniBook X N150 running Linux 7.3.7, loading the tables changed `KBCD` from `00` to `03` and back to `00`.

## Alternatives

- **`chuwi-ltsm-hack` (out-of-tree module)** allows the service to call only `LTSM` but requires a separate kernel module build. It remains available as `backend = "sysfs"`.
- **eBPF** provides no way to call `acpi_evaluate_object` from BPF.
- **A Rust kernel module** lacks safe wrappers for ACPI methods and sysfs attributes and still requires an out-of-tree build.
- **Writing `KBCD` via `ec_sys` (`write_support`) and emitting events via uinput** leaves `PB1E` unchanged because of `STRICT_DEVMEM`. The firmware would re-enable the keyboard on resume. This approach would also allow writes to the entire EC.
- **The AML debugger (`acpidbg`)** requires `CONFIG_ACPI_DEBUGGER`, which is disabled.
- **WMI** requires a WMI device, which the DSDT lacks.

## Consequences

- The default backend works without an out-of-tree kernel module.
- The service can execute arbitrary AML. The sysfs backend limits it to calling `LTSM`. To mitigate the risk, grant only `CAP_DAC_OVERRIDE` and restrict writes to `acpi/table`.
- Kernel lockdown (`LOCKDOWN_ACPI_TABLES`) prevents this approach. Use the sysfs backend when lockdown is enabled.
- The kernel appears to reuse identical tables, leaving only two tables after repeated loads. Logs from the device showed no new registrations on subsequent loads.
