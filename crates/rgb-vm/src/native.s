.section .text.rgb_native, "ax"
; GBDK banked oldcall presents its first argument at SP+6. All bridge
; functions have zero LLVM arguments and leave callee-saved registers intact.
.macro load_word symbol
    ld hl, \symbol
    ld a, (hl+)
    ld h, (hl)
    ld l, a
.endm
.globl _rgb_native_call
_rgb_native_call:
    push bc
    push de
    load_word _rgb_native_fn
    push hl
    ld a, (_rgb_native_flag)
    push af
    inc sp
    load_word _rgb_native_ctx
    push hl
    push hl
    push hl
    load_word _rgb_native_fn
    rst 0x20
    add sp, 9
    pop de
    pop bc
    ret

.globl _rgb_native_inline
_rgb_native_inline:
    push bc
    push de
    load_word _rgb_native_ctx
    push hl
    push hl
    push hl
    ld de, .Linline_return
    push de
    push hl
    load_word _rgb_native_fn
    rst 0x20
    ; VM_ENDASM has left the address of the next GBVM opcode on the stack.
    pop de
    pop hl
    ld (hl), e
    inc hl
    ld (hl), d
    ret
.Linline_return:
    add sp, 6
    pop de
    pop bc
    ret

.globl _rgb_native_invoke
_rgb_native_invoke:
    push bc
    push de
    load_word _rgb_native_frame
    push hl
    ld a, (_rgb_native_flag)
    push af
    inc sp
    load_word _rgb_native_ctx
    push hl
    ; Saved address and AF slots of GBDK's banked oldcall trampoline.
    push hl
    push af
    load_word _rgb_native_fn
    rst 0x20
    ld a, e
    ld (_rgb_native_flag), a
    add sp, 9
    pop de
    pop bc
    ret
