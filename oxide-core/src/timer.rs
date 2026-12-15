use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering};

static TICKS_PER_SECOND: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    let ticks: u64;

    unsafe {
        asm!(
            "rdtime {ticks}",
            ticks = out(reg) ticks,
            options(nomem, nostack),
        );
    }

    ticks
}

fn seconds(seconds: u64) -> u64 {
    TICKS_PER_SECOND.load(Ordering::Relaxed) * seconds
}

fn milliseconds(milliseconds: u64) -> u64 {
    (TICKS_PER_SECOND.load(Ordering::Relaxed) / 1_000) * milliseconds
}

fn microseconds(microseconds: u64) -> u64 {
    (TICKS_PER_SECOND.load(Ordering::Relaxed) / 1_000_000) * microseconds
}

#[allow(unused_variables)]
fn set_timer(deadline: u64) {
    #[allow(unused_mut)]
    let mut error: isize = 0;

    #[cfg(target_arch = "riscv64")]
    unsafe {
        asm!(
            "ecall",
            inlateout("a0") deadline => error,
            lateout("a1") _,
            in("a6") 0usize,            // set_timer function
            in("a7") 0x5449_4D45usize,  // "TIME" extension
            options(nostack),
        );
    }

    assert_eq!(error, 0, "SBI set_timer failed");
}

fn schedule_next() {
    let interval = milliseconds(500);
    set_timer(now() + interval);
}

pub fn handle_interrupt() {
    schedule_next();

    crate::println!("timer:tick");
}

pub fn init(frequency: crate::device_tree::TimebaseFrequency) {
    TICKS_PER_SECOND.store(frequency.hz(), Ordering::Relaxed);

    // Program a deadline before enabling delivery.
    schedule_next();

    unsafe {
        // sie.SITE: enable supervisor timer interrupts.
        asm!(
            "csrs sie, {mask}",
            mask = in(reg) 1usize << 5,
            options(nostack),
        );

        // sstatus.SIE: globally enable supervisor interrupts.
        asm!("csrsi sstatus, 2", options(nostack),);
    }
}
