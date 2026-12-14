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

### VisionFive 2 status

The VisionFive 2 linker configuration is a **placeholder**, not a verified board
port. Its current address is the DRAM base and may overlap firmware. Verify the
OpenSBI/U-Boot memory reservations and choose a safe kernel load address before
booting. Console compatibility and the bootloader handoff also remain unverified.
`xtask run` supports QEMU only; board boot scripts and SD-card images are not yet
provided.

## Roadmap

Target: QEMU `virt` (RV64GC, OpenSBI, S-mode). Board ports come later.

### Phase 0: Boot and bring-up
- [x] Entry in assembly: stack setup, `.bss` clearing, jump to `kmain`
- [x] Multi-platform linker scripts (`qemu-virt`, provisional `visionfive2`)
- [x] `xtask` build/run tooling (ELF + raw binary)
- [x] SBI console (`print!`/`println!`)
- [x] Panic handler

### Phase 1: Traps and time
- [x] Trap entry/exit with full `TrapFrame` save/restore
- [x] Decode `scause` into exceptions and interrupts
- [x] Breakpoint handling (`ebreak` round-trip)
- [x] Timer interrupts with SBI `TIME` (period from DTB `timebase-frequency`)
- [ ] Stack-overflow detection (guard page, once paging exists)
- [x] Correct `sepc` advance for compressed (2-byte) instructions

### Phase 2: Discovery and physical memory
- [x] Parse the firmware DTB (`fdt` crate)
- [x] Read RAM regions, `/memreserve/` entries and `/reserved-memory`
- [x] Collect RAM regions into a fixed-size table (no heap yet)
- [x] Record reservations: kernel image, DTB blob, firmware regions
- [x] Physical frame allocator: bitmap allocator (4 KiB pages)
- [x] Frame `free` support (bitmap, with double-free detection)
- [x] Boot self-test: exhaust the allocator; check alignment, ordering and that reservations are never handed out
- [x] Self-test `free`: allocate/free/reallocate frames
- [ ] Move the pure memory logic (reservations, RAM regions, bitmap) into a host-testable `no_std` crate for real unit tests

### Phase 3: Kernel heap
- [ ] Spinlock (`AtomicBool`) and interrupt-safe locking
- [ ] `#[global_allocator]` backed by the frame allocator
- [ ] Enable `extern crate alloc` (`Box`, `Vec`, `BTreeMap`)

### Phase 4: Virtual memory (Sv39)
- [ ] Page-table types and a mapping API (map/unmap/translate)
- [ ] Kernel address space: identity map, then a higher-half kernel
- [ ] Map sections with correct permissions (`R-X` text, `R--` rodata, `RW-` data)
- [ ] Enable `satp`, `sfence.vma`, page-fault diagnostics

### Phase 5: Devices
- [ ] Direct NS16550A UART driver (replace SBI console)
- [ ] PLIC: external interrupts, UART receive interrupts
- [ ] Virtio-mmio discovery from the DTB
- [ ] virtio-blk driver

### Phase 6: Multitasking
- [ ] Kernel threads with context switching
- [ ] Preemptive round-robin scheduler driven by the timer
- [ ] Secondary harts with SBI HSM; per-hart data via `tp`
- [ ] SMP-safe locking and IPIs

### Phase 7: User space
- [ ] U-mode switch with separate kernel stack per task
- [ ] System call interface (`ecall` from U-mode)
- [ ] ELF loader
- [ ] First user program (`init`)

### Phase 8: Storage and beyond
- [ ] VFS layer and a simple filesystem
- [ ] Pipes, signals, a shell
- [ ] Verified VisionFive 2 port

## License

Licensed under the GNU General Public License, version 3 or (at your option)
any later version (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
