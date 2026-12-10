#![no_std]
#![no_main]

mod console;
mod device_tree;
mod memory;
mod panic;
mod timer;
mod trap;

use core::arch::asm;

core::arch::global_asm!(include_str!("bootstrap.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kmain(hart_id: usize, dtb_address: usize) -> ! {
    trap::init();

    // SAFTEY:
    // We rely on the firmware handoff to supply a valid, readable DTB.
    // Is this early itentity-mapped environment, its physical address
    // is directly usable as a pointer. The blob must remain unchanged
    // and readable while the parser borrows it.
    let device_tree = unsafe { fdt::Fdt::from_ptr(dtb_address as *const u8) }
        .expect("invalid firmware device tree");

    device_tree::print_memory_map(&device_tree).expect("invalid physical memory description");

    let platform = device_tree::PlatformInfo::from_fdt(&device_tree)
        .expect("missing or invalid platform information");

    println!("timebase-frequency:{}hz", platform.timebase_frequency.hz());

    timer::init(platform.timebase_frequency.clone());

    println!("oxide-kernel:starting");
    println!("boot-hart_id:{}", hart_id);
    println!("device-tree-address:{:#x}", dtb_address);

    unsafe {
        asm!(".option push", ".option norvc", "ebreak", ".option pop",);
    }
    println!("breakpoint:returned");

    loop {
        unsafe { asm!("wfi") };
    }
}
