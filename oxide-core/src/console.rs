//cspell: ignore eusize

use core::fmt::{self, Write};

#[allow(unused_variables)]
fn write_byte(byte: u8) -> fmt::Result {
    #[allow(unused_mut)]
    let mut error: isize = 0;

    #[cfg(target_arch = "riscv64")]
    unsafe {
        core::arch::asm!(
            "ecall",
            inlateout("a0") usize::from(byte) => error,
            lateout("a1") _,
            in("a6") 2usize,
            in("a7") 0x4442434Eusize,
            options(nostack),
        );
    }

    match error {
        0 => Ok(()),
        _ => Err(fmt::Error),
    }
}

struct Console;

impl Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            // Add carriage return before newline
            if byte == b'\n' {
                write_byte(b'\r')?;
            }

            write_byte(byte)?;
        }

        Ok(())
    }
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments<'_>) {
    // No panic on console errors
    let _ = Console.write_fmt(args);
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::console::_print(core::format_args!($($arg)*))
    }
}

#[macro_export]
macro_rules! println {
    () => {
        $crate::print!("\n")
    };
    ($($arg:tt)*) => {
        $crate::print!("{}\n", core::format_args!($($arg)*))
    }
}
