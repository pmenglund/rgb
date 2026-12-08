/* Benchmark entry for the pinned C runtime. No VM instruction tracing. */
#include <gb/gb.h>
#include <rand.h>
#include "vm.h"

const UBYTE rgb_program[256] = {VM_OP_STOP};
volatile UBYTE rgb_finished;
volatile UBYTE rgb_result;

void core_reset_hook(void) {}

/* Independent check of the emulator clock: eight single-byte NOPs. */
void rgb_clock_check(void) NAKED NONBANKED {
    __asm
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        ret
    __endasm;
}

void test(void) {
    rgb_clock_check();
    script_runner_init(TRUE);
    initrand(1);
    script_execute(0, (UBYTE *)rgb_program, 0, 0);
    wait_vbl_done();
    do {
        disable_interrupts();
        rgb_result = script_runner_update();
        enable_interrupts();
        if (rgb_result == RUNNER_IDLE) wait_vbl_done();
    } while (rgb_result == RUNNER_IDLE || rgb_result == RUNNER_BUSY);
    rgb_finished = 1;
    for (;;) wait_vbl_done();
}
