#![no_std]
#![no_main]

mod console;
mod panic;
mod trap;

use core::arch::asm;

core::arch::global_asm!(include_str!("bootstrap.s"));

#[unsafe(no_mangle)]
pub extern "C" fn kmain(hart_id: usize, dtb_address: usize) -> ! {
    trap::init();

    println!("oxide-kernel:starting");
    println!("boot-hart_id:{}", hart_id);
    println!("device-tree-address:{:#x}", dtb_address);

    unsafe {
        asm!(".option push", ".option norvc", "ebreak", ".option pop",);
    }
    println!("returned from breakpoint");

    loop {
        unsafe { asm!("wfi") };
    }
}
