//cspell: words kmain

#![no_std]
#![no_main]

extern crate alloc;

mod bitmap_allocator;
mod console;
mod device_tree;
mod memory;
mod panic;
mod sync;
mod timer;
mod trap;

use core::{arch::asm, ptr::null_mut};

use crate::memory::PAGE_SIZE;

pub struct KernelAllocator(sync::SpinLock<bitmap_allocator::BitmapAllocator>);

impl KernelAllocator {
    pub fn init(&self, ram: &memory::RamRegions, reservations: &memory::Reservations) {
        self.0.lock().init(ram, reservations);
    }

    pub fn lock(&self) -> sync::SpinLockGuard<'_, bitmap_allocator::BitmapAllocator> {
        self.0.lock()
    }

    pub fn try_lock(&self) -> Option<sync::SpinLockGuard<'_, bitmap_allocator::BitmapAllocator>> {
        self.0.try_lock()
    }
}

unsafe impl core::alloc::GlobalAlloc for KernelAllocator {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        if layout.size() > PAGE_SIZE as usize || layout.align() > PAGE_SIZE as usize {
            return null_mut();
        }

        match self.lock().alloc() {
            None => null_mut(),
            Some(frame_address) => frame_address as usize as *mut u8,
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: core::alloc::Layout) {
        self.lock().free(ptr as u64);
    }
}

#[global_allocator]
static ALLOCATOR: KernelAllocator =
    KernelAllocator(sync::SpinLock::<bitmap_allocator::BitmapAllocator>::new(
        bitmap_allocator::BitmapAllocator::new(),
    ));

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

    ALLOCATOR.init(&ram_regions, &memory_reservations);

    let mut allocator_lock = ALLOCATOR.lock();
    println!("memory-free-frames:{}", allocator_lock.free_count());

    allocator_lock.self_test(&ram_regions, &memory_reservations);
    drop(allocator_lock);

    sync::self_test();
    heap_self_test();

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

/// Exercises `Box` and `Vec` through the global allocator.
///
/// The frame-backed allocator serves one 4 KiB frame per allocation, so this
/// test stays within one page per allocation and checks that every frame is
/// returned on drop.
fn heap_self_test() {
    use alloc::{boxed::Box, vec::Vec};

    let free_before = ALLOCATOR.lock().free_count();

    {
        let a = Box::new(0xDEAD_BEEF_u64);
        let b = Box::new(0x1234_5678_u64);
        assert_eq!(*a, 0xDEAD_BEEF);
        assert_eq!(*b, 0x1234_5678);

        let a_address = &*a as *const u64 as usize;
        let b_address = &*b as *const u64 as usize;
        assert_ne!(a_address, b_address, "two boxes share an address");
        assert_eq!(a_address % PAGE_SIZE as usize, 0, "box is not page-aligned");

        // 8 bytes * 100 fits in one frame; with_capacity avoids regrowing.
        let mut values: Vec<u64> = Vec::with_capacity(100);
        for i in 0..100 {
            values.push(i * 3);
        }
        assert_eq!(values.iter().sum::<u64>(), 3 * (99 * 100 / 2));

        assert_eq!(ALLOCATOR.lock().free_count(), free_before - 3);
    }

    assert_eq!(
        ALLOCATOR.lock().free_count(),
        free_before,
        "heap leaked or double-freed frames"
    );
    println!("self-test:heap:ok");
}
