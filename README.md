# oxide-kernel

A learning-focused, bare-metal RISC-V kernel written in Rust and assembly.
The aim is to understand how kernels work by building one step at a time:
bootstrapping, traps, memory management, and eventually processes and user space.
This is an experimental project, not a production-ready operating system.

## Run

With Nix and flakes enabled:

```sh
nix develop
cargo xtask run
```

QEMU uses its bundled OpenSBI firmware. Use **Ctrl+A, then X** to exit.

## Build

```sh
cargo xtask build                                      # QEMU virt, debug
cargo xtask build --platform qemu-virt --release
cargo xtask build --platform visionfive2 --release     # provisional, see below
cargo xtask run --release                              # QEMU virt only
cargo xtask --help
```

The Clap-based `xtask` runs on the host and builds `oxide-core` for
`riscv64gc-unknown-none-elf`. Build caches are separated under `target/<platform>/`.
Artifacts go into `dist/<platform>/<debug|release>/`:

- `oxide-kernel.elf`: executable with symbols, also used to launch QEMU.
- `oxide-kernel.bin`: raw binary for boot methods that require it; **not** an SD-card image.

Conversion uses `llvm-objcopy` from the toolchain's `llvm-tools-preview` component,
already declared in `rust-toolchain.toml`.

`oxide-core/build.rs` selects `linker/<platform>.ld` through `OXIDE_PLATFORM`
(default: `qemu-virt`) and tracks changes to it and `linker/common.ld` for relinking.
The xtask sets that variable automatically. The workspace no longer defaults to
cross-compilation so that the xtask and its tests build for the host. For a direct
kernel build, use `cargo build -p oxide-core --target riscv64gc-unknown-none-elf`.

### Zed editor

`.zed/settings.json` overrides rust-analyzer's check command to check `xtask`
(and its tests) on the host and `oxide-core` for RISC-V. This prevents host-compiler
errors about RISC-V registers in editor diagnostics. It requires `sh` and Cargo
on the editor's PATH. Restart the Rust language server after changing the settings.

This configures compiler diagnostics, not per-crate semantic-analysis targets;
target-specific `cfg` analysis may still need additional configuration as the
kernel grows.

### VisionFive 2 status

The VisionFive 2 linker configuration is a **placeholder**, not a verified board
port. Its current address is the DRAM base and may overlap firmware. Verify the
OpenSBI/U-Boot memory reservations and choose a safe kernel load address before
booting. Console compatibility and the bootloader handoff also remain unverified.
`xtask run` supports QEMU only; board boot scripts and SD-card images are not yet
provided.

## License

Licensed under the GNU General Public License, version 3 or (at your option)
any later version (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
