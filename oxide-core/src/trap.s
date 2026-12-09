    .section .text.trap
    .balign 4
    .globl trap_entry
    .type trap_entry, @function
trap_entry:
    # Reserve stack space for a `TrapFrame`
    addi sp, sp, -288

    # Save all interrupted general-purpose registers.
    sd zero,     0(sp)     # x0
    sd ra,       8(sp)     # x1

    # Save the original t0 before using it.
    sd t0,      40(sp)     # x5

    # sp has already been decreased by 288.
    # Recover its interrupted value for the x2 slot.
    addi t0, sp, 288
    sd t0,      16(sp)     # x2: interrupted sp

    sd gp,      24(sp)     # x3
    sd tp,      32(sp)     # x4
    # x5 / t0 was saved above.
    sd t1,      48(sp)     # x6
    sd t2,      56(sp)     # x7
    sd s0,      64(sp)     # x8
    sd s1,      72(sp)     # x9
    sd a0,      80(sp)     # x10
    sd a1,      88(sp)     # x11
    sd a2,      96(sp)     # x12
    sd a3,     104(sp)     # x13
    sd a4,     112(sp)     # x14
    sd a5,     120(sp)     # x15
    sd a6,     128(sp)     # x16
    sd a7,     136(sp)     # x17
    sd s2,     144(sp)     # x18
    sd s3,     152(sp)     # x19
    sd s4,     160(sp)     # x20
    sd s5,     168(sp)     # x21
    sd s6,     176(sp)     # x22
    sd s7,     184(sp)     # x23
    sd s8,     192(sp)     # x24
    sd s9,     200(sp)     # x25
    sd s10,    208(sp)     # x26
    sd s11,    216(sp)     # x27
    sd t3,     224(sp)     # x28
    sd t4,     232(sp)     # x29
    sd t5,     240(sp)     # x30
    sd t6,     248(sp)     # x31

    csrr t0, sepc
    sd t0, 256(sp)

    csrr t0, sstatus
    sd t0, 264(sp)

    csrr t0, scause
    sd t0, 272(sp)

    csrr t0, stval
    sd t0, 280(sp)

    # Pass trap frame to rust handler.
    mv a0, sp
    call rust_trap_handler
