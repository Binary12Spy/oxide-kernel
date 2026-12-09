use core::arch::asm;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    crate::println!("\nKERNEL PANIC: {}", info);

    loop {
        unsafe { asm!("wfi") };
    }
}
