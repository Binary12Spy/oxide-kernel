    .section .text.entry
    .globl _start
_start:
    # OpenSBI enters in S-mode on the selected boot hart.
    # Preserve a0 (hart ID) and a1 (device-tree address) for kmain.
    # Secondary harts remain stopped until started through SBI HSM.

    # Set up the stack
    la sp, _stack_top

    # Zero .bss
    la t0, __bss_start
    la t1, __bss_end
1:
    bgeu t0, t1, 3f
    sd zero, 0(t0)
    addi t0, t0, 8
    j 1b
3:
    call kmain

2:
    wfi
    j 2b

    .section .bss.stack
    .align 12
    .globl _stack_bottom
_stack_bottom:
    .space 4096 * 16
    .globl _stack_top
_stack_top:
