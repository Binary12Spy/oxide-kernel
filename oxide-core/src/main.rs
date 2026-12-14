//cspell: words kmain

#![no_std]
#![no_main]

mod bitmap_allocator;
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

    // SAFETY:
    // We rely on the firmware handoff to supply a valid, readable DTB.
    // In this early identity-mapped environment, its physical address
    // is directly usable as a pointer. The blob must remain unchanged
    // and readable while the parser borrows it.
    let device_tree = unsafe { fdt::Fdt::from_ptr(dtb_address as *const u8) }
        .expect("invalid firmware device tree");

    let mut memory_reservations = memory::Reservations::new();
    memory::reserve_kernel_image(&mut memory_reservations).expect("cannot reserve kernel image");
    memory_reservations
        .reserve(
            dtb_address as u64,
            device_tree.total_size() as u64,
            memory::ReservationKind::DeviceTree,
        )
        .expect("cannot reserve device tree");
    device_tree::collect_firmware_reservations(&device_tree, &mut memory_reservations)
        .expect("cannot reserve firmware regions");

    // Print reservations
    for reservation in memory_reservations.iter() {
        println!(
            "memory-reservation:range_[{:#x},{:#x})|kind_{:?}",
            reservation.start, reservation.end, reservation.kind
        );
    }

    let mut ram_regions = memory::RamRegions::new();
    device_tree::collect_ram_regions(&device_tree, &mut ram_regions)
        .expect("cannot collect ram regions");

    // Print regions
    for region in ram_regions.iter() {
        println!("ram-region:range_[{:#x},{:#x})", region.start, region.end)
    }

    static mut BITMAP_ALLOCATOR: bitmap_allocator::BitmapAllocator =
        bitmap_allocator::BitmapAllocator::new();
    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(BITMAP_ALLOCATOR) };
    allocator.init(&ram_regions, &memory_reservations);
    println!("memory-free-frames:{}", allocator.free_count());

    allocator.self_test(&ram_regions, &memory_reservations);

    let platform_info = device_tree::PlatformInfo::from_fdt(&device_tree)
        .expect("missing or invalid platform information");

    println!(
        "timebase-frequency:{}hz",
        platform_info.timebase_frequency.hz()
    );

    timer::init(platform_info.timebase_frequency);

    println!("oxide-kernel:starting");
    println!("boot-hart_id:{}", hart_id);
    println!("device-tree-address:{:#x}", dtb_address);

    breakpoint_self_test();

    loop {
        unsafe { asm!("wfi") };
    }
}

/// Checks that `ebreak` resumes correctly for both instruction lengths.
/// A marker instruction after each `ebreak` is skipped if the trap handler
/// advances `sepc` too far, so a wrong length is detected.
fn breakpoint_self_test() {
    let mut flag: usize = 0;
    unsafe {
        asm!(
            ".option push",
            ".option norvc",
            "ebreak",
            "li {flag}, 1",
            ".option pop",
            flag = inout(reg) flag,
        );
    }
    assert_eq!(flag, 1);
    println!("breakpoint:returned");

    flag = 0;
    unsafe {
        asm!(
            ".option push",
            ".option rvc",
            "ebreak",
            "li {flag}, 1",
            ".option pop",
            flag = inout(reg) flag,
        );
    }
    assert_eq!(flag, 1);
    println!("compressed-breakpoint:returned");
}
