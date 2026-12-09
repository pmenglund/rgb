#include "RGBPocket.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    assert(argc == 3);
    RPGame game = 0;
    RPStatus state = {0};
    RPImage image = 0;
    uint8_t pixels[RP_RGB_BYTES + 1];
    uint64_t frame = 0;
    assert(rp_open(NULL, NULL, NULL, &game) == RP_ARGUMENT);
    assert(rp_open(argv[1], NULL, NULL, NULL) == RP_ARGUMENT);
    assert(rp_open(argv[2], NULL, NULL, &game) == RP_ROM && !game);
    for (int i = 0; i < 12; ++i) {
        assert(rp_open(argv[1], NULL, NULL, &game) == RP_OK);
        assert(rp_save_difference(game, NULL) == RP_ARGUMENT);
        assert(rp_save_difference(game, argv[2]) == RP_BUSY);
        assert(rp_status(game, NULL) == RP_ARGUMENT);
        assert(rp_status(game, &state) == RP_OK);
        assert(state.manual && !state.frame && !state.running && !state.buttons);
        assert(rp_capture(game, &image) == RP_NOT_READY);
        assert(rp_run(game, 2) == RP_ARGUMENT);
        assert(rp_input(game, 0x81) == RP_OK);
        assert(rp_step(game) == RP_OK);
        assert(rp_status(game, &state) == RP_OK && state.frame == 1 && state.buttons == 0x81);
        assert(rp_capture(game, &image) == RP_OK);
        assert(rp_release(game) == RP_CLOSED && rp_close(image) == RP_CLOSED);
        assert(rp_close(game) == RP_OK && rp_close(game) == RP_CLOSED);
        assert(rp_save_difference(game, argv[2]) == RP_CLOSED);
        assert(rp_step(game) == RP_CLOSED);
        memset(pixels, 17, sizeof pixels);
        assert(rp_copy(image, NULL, sizeof pixels, &frame) == RP_ARGUMENT);
        assert(rp_copy(image, pixels, sizeof pixels, NULL) == RP_ARGUMENT);
        assert(rp_copy(image, pixels, RP_RGB_BYTES-1, &frame) == RP_ARGUMENT);
        assert(pixels[0] == 17 && pixels[RP_RGB_BYTES-1] == 17);
        assert(rp_copy(image, pixels, sizeof pixels, &frame) == RP_OK);
        assert(frame == 1 && pixels[RP_RGB_BYTES] == 17);
        assert(rp_release(image) == RP_OK && rp_release(image) == RP_CLOSED);
        assert(rp_copy(image, pixels, sizeof pixels, &frame) == RP_CLOSED);
    }
    puts("C bridge passed 12 lifetimes, stale tokens, invalid ROM and buffer guard checks.");
}
