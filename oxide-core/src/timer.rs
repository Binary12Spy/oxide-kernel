use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering};

static INTERVAL_TICKS: AtomicU64 = AtomicU64::new(0);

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

fn set_timer(deadline: u64) {
    let error: isize;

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
    let interval = INTERVAL_TICKS.load(Ordering::Relaxed);
    set_timer(now() + interval);
}

pub fn handle_interrupt() {
    schedule_next();

    crate::println!("timer:tick");
}

pub fn init(frequency: crate::device_tree::TimebaseFrequency) {
    INTERVAL_TICKS.store(frequency.hz(), Ordering::Relaxed);

    // Program a deadline before enabling delivery.
    schedule_next();

    unsafe {
        // sie.SITE: enable supervisor timer interrupts.
        asm!(
            "csrs sie, {mask}",
            mask = in(reg) 1usize << 5,
            options(nostack),
        );

        // sstatus.SIE: globally enable supervisor interupts.
        asm!("csrsi sstatus, 2", options(nostack),);
    }
}
