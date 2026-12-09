# oxide-kernel

A learning-focused, bare-metal RISC-V kernel written in Rust and assembly.
The aim is to understand how kernels work by building one step at a time:
bootstrapping, traps, memory management, and eventually processes and user space.
This is an experimental project, not a production-ready operating system.

## Run

With Nix and flakes enabled:

```sh
nix develop
cargo run
```

QEMU uses its bundled OpenSBI firmware. Use **Ctrl+A, then X** to exit.

## License

Licensed under the GNU General Public License, version 3 or (at your option)
any later version (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the full text.
