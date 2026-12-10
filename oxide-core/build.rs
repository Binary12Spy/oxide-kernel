use std::{env, path::Path};

fn main() {
    println!("cargo:rerun-if-env-changed=OXIDE_PLATFORM");
    let platform = env::var("OXIDE_PLATFORM").unwrap_or_else(|_| "qemu-virt".into());
    let script = match platform.as_str() {
        "qemu-virt" => "qemu-virt.ld",
        "visionfive2" => "visionfive2.ld",
        _ => panic!("unsupported OXIDE_PLATFORM: {platform}"),
    };
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let linker = Path::new(&manifest).parent().unwrap().join("linker");
    for file in ["common.ld", script] {
        println!("cargo:rerun-if-changed={}", linker.join(file).display());
    }
    // Also lets INCLUDE common.ld resolve independently of Cargo's working directory.
    println!("cargo:rustc-link-search=native={}", linker.display());
    println!(
        "cargo:rustc-link-arg-bin=oxide-core=-T{}",
        linker.join(script).display()
    );
}
