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

// On RV64 this is 256 bytes
#[repr(C, align(16))]
#[derive(Debug)]
pub struct GeneralPurposeRegisters {
    /// ABI: `zero`, Hardware: `x0` — hardwired zero; saved for layout uniformity.
    pub zero: usize,
    /// ABI: `ra`, Hardware: `x1` — return address.
    pub return_address: usize,
    /// ABI: `sp`, Hardware: `x2` — interrupted stack pointer (reconstructed in trap.s).
    pub stack_pointer: usize,
    /// ABI: `gp`, Hardware: `x3` — global pointer (points into .data/.bss).
    pub global_pointer: usize,
    /// ABI: `tp`, Hardware: `x4` — thread pointer (points to per-hart/thread-local storage).
    pub thread_pointer: usize,
    /// ABI: `t0`, Hardware: `x5` — temporary 0 / alternate link register.
    pub temporary0: usize,
    /// ABI: `t1`, Hardware: `x6` — temporary 1.
    pub temporary1: usize,
    /// ABI: `t2`, Hardware: `x7` — temporary 2.
    pub temporary2: usize,
    /// ABI: `s0` / `fp`, Hardware: `x8` — saved 0 / frame pointer.
    pub saved0: usize,
    /// ABI: `s1`, Hardware: `x9` — saved 1.
    pub saved1: usize,
    /// ABI: `a0`, Hardware: `x10` — argument 0 / return value.
    pub argument0: usize,
    /// ABI: `a1`, Hardware: `x11` — argument 1 / return value.
    pub argument1: usize,
    /// ABI: `a2`, Hardware: `x12` — argument 2.
    pub argument2: usize,
    /// ABI: `a3`, Hardware: `x13` — argument 3.
    pub argument3: usize,
    /// ABI: `a4`, Hardware: `x14` — argument 4.
    pub argument4: usize,
    /// ABI: `a5`, Hardware: `x15` — argument 5.
    pub argument5: usize,
    /// ABI: `a6`, Hardware: `x16` — argument 6.
    pub argument6: usize,
    /// ABI: `a7`, Hardware: `x17` — argument 7 / SBI call identifier.
    pub argument7: usize,
    /// ABI: `s2`, Hardware: `x18` — saved 2.
    pub saved2: usize,
    /// ABI: `s3`, Hardware: `x19` — saved 3.
    pub saved3: usize,
    /// ABI: `s4`, Hardware: `x20` — saved 4.
    pub saved4: usize,
    /// ABI: `s5`, Hardware: `x21` — saved 5.
    pub saved5: usize,
    /// ABI: `s6`, Hardware: `x22` — saved 6.
    pub saved6: usize,
    /// ABI: `s7`, Hardware: `x23` — saved 7.
    pub saved7: usize,
    /// ABI: `s8`, Hardware: `x24` — saved 8.
    pub saved8: usize,
    /// ABI: `s9`, Hardware: `x25` — saved 9.
    pub saved9: usize,
    /// ABI: `s10`, Hardware: `x26` — saved 10.
    pub saved10: usize,
    /// ABI: `s11`, Hardware: `x27` — saved 11.
    pub saved11: usize,
    /// ABI: `t3`, Hardware: `x28` — temporary 3.
    pub temporary3: usize,
    /// ABI: `t4`, Hardware: `x29` — temporary 4.
    pub temporary4: usize,
    /// ABI: `t5`, Hardware: `x30` — temporary 5.
    pub temporary5: usize,
    /// ABI: `t6`, Hardware: `x31` — temporary 6.
    pub temporary6: usize,
}

// On RV64 this is 288 bytes
#[repr(C, align(16))]
#[derive(Debug)]
pub struct TrapFrame {
    pub general_purpose: GeneralPurposeRegisters,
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
    // Handle the event, potentially modifying the saved state.
    // Return only when it is safe to resume.
    match frame.cause() {
        TrapCause::Exception(Exception::Breakpoint) => {
            crate::println!("breakpoint:{:#x}", frame.sepc);
            frame.sepc += instruction_length(frame.sepc);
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

fn instruction_length(address: usize) -> usize {
    let address_pointer = address as *const u16;
    let instruction_value = unsafe { address_pointer.read() };

    if instruction_value & 0b11 == 0b11 {
        4usize
    } else {
        2usize
    }
}

// Tests
const _: () = {
    assert!(core::mem::size_of::<GeneralPurposeRegisters>() == 256);
    assert!(core::mem::size_of::<TrapFrame>() == 288);
    assert!(core::mem::align_of::<TrapFrame>() == 16);
    assert!(core::mem::offset_of!(TrapFrame, sepc) == 256);
    assert!(core::mem::offset_of!(TrapFrame, sstatus) == 264);
    assert!(core::mem::offset_of!(TrapFrame, scause) == 272);
    assert!(core::mem::offset_of!(TrapFrame, stval) == 280);
};
