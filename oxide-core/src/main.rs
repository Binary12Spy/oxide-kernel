//cspell: words kmain

#![no_std]
#![no_main]

mod console;
mod device_tree;
mod frame_allocator;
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

    let mut frame_allocator =
        frame_allocator::BumpAllocator::new(&ram_regions, &memory_reservations);
    let mut first: Option<u64> = None;
    let mut previous: Option<u64> = None;
    let mut count = 0;
    loop {
        match frame_allocator.alloc() {
            None => break,
            Some(frame) => {
                first.get_or_insert(frame);
                assert!(previous.is_none_or(|previous| frame > previous));
                assert!(frame % memory::PAGE_SIZE == 0);
                assert!(!memory_reservations.overlaps(frame, frame + memory::PAGE_SIZE));
                previous = Some(frame);
                count += 1;
            }
        }
    }
    println!(
        "memory-exhaustion:first_{:#x?}|last_{:#x?}|count_{}",
        first, previous, count
    );
    // while let Some(allocated_memory) = frame_allocator.alloc() {
    //     assert!(allocated_memory % memory::PAGE_SIZE == 0);
    //     assert!(
    //         !memory_reservations.overlaps(allocated_memory, allocated_memory + memory::PAGE_SIZE)
    //     );
    // }

    let platform_info = device_tree::PlatformInfo::from_fdt(&device_tree)
        .expect("missing or invalid platform information");

    println!(
        "timebase-frequency:{}hz",
        platform_info.timebase_frequency.hz()
    );

    timer::init(platform_info.timebase_frequency);

    println!("oxide-kernel:starting");
    // println!("boot-hart_id:{}", hart_id);
    // println!("device-tree-address:{:#x}", dtb_address);

    // Breakpoint test
    // unsafe {
    //     asm!(".option push", ".option norvc", "ebreak", ".option pop",);
    // }
    // println!("breakpoint:returned");

    loop {
        unsafe { asm!("wfi") };
    }
}
