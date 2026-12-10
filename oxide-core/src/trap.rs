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

impl TrapFrame {
    pub fn cause(&self) -> TrapCause {
        TrapCause::from_raw(self.scause)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrapCause {
    Exception(Exception),
    Interrupt(Interrupt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exception {
    InstructionAddressMisaligned,
    InstructionAccessFault,
    IllegalInstruction,
    Breakpoint,
    LoadAddressMisaligned,
    LoadAccessFault,
    StoreAddressMisaligned,
    StoreAccessFault,
    UserEcall,
    SupervisorEcall,
    InstructionPageFault,
    LoadPageFault,
    StorePageFault,
    Unknown(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Interrupt {
    SupervisorSoftware,
    SupervisorTimer,
    SupervisorExternal,
    Unknown(usize),
}

impl TrapCause {
    pub fn from_raw(scause: usize) -> Self {
        let interrupt_bit = 1usize << (usize::BITS - 1);
        let code = scause & !interrupt_bit;

        if scause & interrupt_bit != 0 {
            Self::Interrupt(match code {
                1 => Interrupt::SupervisorSoftware,
                5 => Interrupt::SupervisorTimer,
                9 => Interrupt::SupervisorExternal,
                other => Interrupt::Unknown(other),
            })
        } else {
            Self::Exception(match code {
                0 => Exception::InstructionAddressMisaligned,
                1 => Exception::InstructionAccessFault,
                2 => Exception::IllegalInstruction,
                3 => Exception::Breakpoint,
                4 => Exception::LoadAddressMisaligned,
                5 => Exception::LoadAccessFault,
                6 => Exception::StoreAddressMisaligned,
                7 => Exception::StoreAccessFault,
                8 => Exception::UserEcall,
                9 => Exception::SupervisorEcall,
                12 => Exception::InstructionPageFault,
                13 => Exception::LoadPageFault,
                15 => Exception::StorePageFault,
                other => Exception::Unknown(other),
            })
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn rust_trap_handler(frame: &mut TrapFrame) {
    // Inspect frame.scause.
    // Handle the event, potentially modifying the saved state.
    // Return only when it is safe to resume.
    match frame.cause() {
        TrapCause::Exception(Exception::Breakpoint) => {
            crate::println!("breakpoint:{:#x}", frame.sepc);

            // Controlled four-byte breakpoint test only.
            frame.sepc += 4;
        }

        TrapCause::Interrupt(Interrupt::SupervisorTimer) => {
            crate::timer::handle_interrupt();
        }

        TrapCause::Exception(exception) => {
            panic!("unhandled-exception: {:?}\n{:#x?}", exception, frame);
        }

        TrapCause::Interrupt(interrupt) => {
            panic!("unhandled-interrupt: {:?}\n{:#x?}", interrupt, frame);
        }
    }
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
