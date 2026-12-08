/* Original Lantern Room shell for the pinned GBVM interpreter. */
#pragma bank 5
#include <gb/gb.h>
#include <gb/hardware.h>
#include "vm.h"
#include "room_assets.h"

#ifdef ROOM_REPLAY
volatile UBYTE room_state[8];
#endif
void core_reset_hook(void) NONBANKED {}

static volatile UBYTE *cell(UBYTE x, UBYTE y) {
    return (volatile UBYTE *)(0x9800u + (UWORD)y * 32u + x);
}

static UBYTE terrain(UBYTE x, UBYTE y) {
    return room_cells[(UWORD)y * 20u + x];
}

static void draw_initial(void) {
    UWORD i;
    UBYTE x, y;
    DISPLAY_OFF;
    for (i = 0; i < sizeof(room_tiles); i++) ((volatile UBYTE *)0x8000u)[i] = room_tiles[i];
    for (y = 0; y < 18; y++) for (x = 0; x < 20; x++) *cell(x, y) = terrain(x, y);
    *cell(PLAYER_X, PLAYER_Y) = 2;
    *cell(LANTERN_X, LANTERN_Y) = 3;
    SCX_REG = SCY_REG = 0;
    BGP_REG = 0xe4;
    LCDC_REG = 0x91;
}

void room_wait(void) {
    while (LY_REG >= 144) {}
    while (LY_REG < 144) {}
}

static void room_play(void) BANKED {
    UBYTE x = PLAYER_X, y = PLAYER_Y, pad = 0, previous = 0, light = 0, active = 0;
#ifdef ROOM_REPLAY
    UBYTE frame = 0;
#endif
    UBYTE old_x, old_y, old_light, nx, ny, fresh, blocked, tile, result;
    script_runner_init(TRUE);
    draw_initial();
    set_interrupts(VBL_IFLAG);
    enable_interrupts();
    for (;;) {
        old_x = x;
        old_y = y;
        old_light = light;
        fresh = pad & ~previous;
        previous = pad;
        nx = x;
        ny = y;
        blocked = 0;
        switch (fresh & 15u) {
            case J_RIGHT: nx++; break;
            case J_LEFT: nx--; break;
            case J_UP: ny--; break;
            case J_DOWN: ny++; break;
        }
        if (nx != x || ny != y) {
            tile = terrain(nx, ny);
            if (tile == 1 || tile == 7 || (nx == LANTERN_X && ny == LANTERN_Y)) blocked = 1;
            else { x = nx; y = ny; }
        }
        if ((fresh & J_A) && !light && !active &&
            ((x == LANTERN_X && (y + 1 == LANTERN_Y || y == LANTERN_Y + 1)) ||
             (y == LANTERN_Y && (x + 1 == LANTERN_X || x == LANTERN_X + 1)))) {
            if (script_execute(0, (UBYTE *)room_script, 0, 0)) active = 1;
        }
        if (active) {
            do { result = script_runner_update(); } while (result == RUNNER_BUSY);
            active = (result == RUNNER_IDLE);
            light = (UBYTE)script_memory[0];
        }
        room_wait();
        if (old_x != x || old_y != y) {
            *cell(old_x, old_y) = terrain(old_x, old_y);
            *cell(x, y) = 2;
        }
        if (light != old_light) *cell(LANTERN_X, LANTERN_Y) = 3 + light;
#ifdef ROOM_REPLAY
        room_state[0] = x;
        room_state[1] = y;
        room_state[2] = blocked;
        room_state[3] = light;
        room_state[4] = active;
        room_state[5] = pad;
        room_state[6] = ++frame;
        room_state[7] = 0xa7;
#endif
        pad = joypad();
    }
}

void test(void) NONBANKED { room_play(); }
