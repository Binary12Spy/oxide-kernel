use core::arch::{asm, global_asm};

global_asm!(include_str!("trap.s"));

unsafe extern "C" {
    fn trap_entry();
}

pub fn init() {
    let address = trap_entry as *const () as usize;

    // trap_entry is 4-byte aligned, so its bottom two bits are zero.
    // Zero in those bits selects stvec's Direct mode.
    unsafe {
        asm!(
            "csrw stvec, {address}",
            address = in(reg) address,
            options(nostack),
        );
    }
}

// On RV64 this is 288 bytes
#[repr(C, align(16))]
#[derive(Debug)]
pub struct TrapFrame {
    /// General purpose registers, indexed bt architectural number.
    /// x[0] is always zero, x[2] holds the interrupted stack pointer.
    pub x: [usize; 32],

    pub sepc: usize,
    pub sstatus: usize,
    pub scause: usize,
    pub stval: usize,
}

#[unsafe(no_mangle)]
extern "C" fn rust_trap_handler(frame: &mut TrapFrame) {
    // Inspect frame.scause.
    // Handle the event, potentially modifying the saved state.
    // Return only when it is safe to resume.
    let frame_address = frame as *const TrapFrame as usize;

    crate::println!("frame-address: {:#x}", frame_address);
    crate::println!("saved-sp:      {:#x}", frame.x[2]);
    panic!("{:#x?}", frame);
}

// Tests
const _: () = {
    assert!(core::mem::size_of::<TrapFrame>() == 288);
    assert!(core::mem::align_of::<TrapFrame>() == 16);
    assert!(core::mem::offset_of!(TrapFrame, sepc) == 256);
    assert!(core::mem::offset_of!(TrapFrame, sstatus) == 264);
    assert!(core::mem::offset_of!(TrapFrame, scause) == 272);
    assert!(core::mem::offset_of!(TrapFrame, stval) == 280);
};
