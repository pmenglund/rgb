/* Test driver for the separately built, pinned GBVM runtime. */
#include <gb/gb.h>
#include <rand.h>
#include "vm.h"

const UBYTE rgb_program[256] = {VM_OP_STOP};
volatile UBYTE rgb_result;
volatile UBYTE rgb_finished;
volatile UBYTE rgb_passes;

void core_reset_hook(void) {}

void rgb_pass_end(void) NONBANKED {
    rgb_passes++;
}

void test(void) {
    script_runner_init(TRUE);
    initrand(1);
    script_execute(0, (UBYTE *)rgb_program, 0, 0);
    do {
        rgb_result = script_runner_update();
        rgb_pass_end();
        if (rgb_result == RUNNER_IDLE) wait_vbl_done();
    } while (rgb_result == RUNNER_IDLE || rgb_result == RUNNER_BUSY);
    rgb_finished = 1;
    for (;;) wait_vbl_done();
}
