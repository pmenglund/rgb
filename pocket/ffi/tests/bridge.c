#include "RGBPocket.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static void check_fault(const char *path) {
    // Same JOYP loop as the engine's fault_reports_the_last_published_picture.
    // With Right held it reaches the unsupported instruction at 0x0106.
    uint8_t rom[32768] = {[0x100] = 0xf0, 0, 0xe6, 1, 0x20, 0xfa, 0xd3, [0x14d] = 0xe7};
    FILE *file = fopen(path, "wbx");
    assert(file && fwrite(rom, 1, sizeof rom, file) == sizeof rom);
    assert(fclose(file) == 0);
    for (uint64_t completed = 0; completed <= 1; ++completed) {
        RPGame game = 0;
        RPStatus state = {0};
        RPImage image = 0;
        assert(rp_open(path, NULL, NULL, &game) == RP_OK);
        assert(rp_status(game, &state) == RP_OK && !state.faulted && state.pc == 0x100);
        if (completed) assert(rp_step(game) == RP_OK);
        assert(rp_input(game, 1) == RP_OK && rp_step(game) == RP_FAULT);
        assert(rp_status(game, &state) == RP_FAULT && state.faulted && !state.running);
        assert(state.frame == completed && state.pc == 0x106 && state.buttons == 1);
        assert(rp_capture(game, &image) == (completed ? RP_OK : RP_NOT_READY));
        if (completed) {
            uint8_t pixels[RP_RGB_BYTES];
            uint64_t frame = 0;
            assert(rp_copy(image, pixels, sizeof pixels, &frame) == RP_OK && frame == 1);
            assert(rp_release(image) == RP_OK);
        }
        assert(rp_close(game) == RP_OK);
    }
    puts("CPU faults reported PC 0x0106 before and after the first picture.");
}

int main(int argc, char **argv) {
    assert(argc == 5);
    check_fault(argv[4]);
    RPGame game = 0;
    RPStatus state = {0};
    RPImage image = 0;
    uint8_t pixels[RP_RGB_BYTES + 1];
    uint64_t frame = 0;
    uint64_t first = 0, last = 0;
    const uint64_t selection[] = {1, 3};
    assert(rp_open(NULL, NULL, NULL, &game) == RP_ARGUMENT);
    assert(rp_open(argv[1], NULL, NULL, NULL) == RP_ARGUMENT);
    assert(rp_open(argv[2], NULL, NULL, &game) == RP_ROM && !game);
    assert(rp_max_history_seconds() == 20);
    assert(rp_open_with_history(argv[1], NULL, NULL, 21, &game) == RP_ARGUMENT && !game);
    for (uint32_t seconds = 0; seconds <= 20; seconds += 20) {
        assert(rp_open_with_history(argv[1], NULL, NULL, seconds, &game) == RP_OK);
        assert(rp_step(game) == RP_OK && rp_step(game) == RP_OK);
        assert(rp_export_bounds(game, &first, &last) == RP_OK);
        assert(first == (seconds ? 1 : 2) && last == 2);
        if (!seconds) {
            assert(rp_export_replay(game, argv[3], selection, 1) == RP_ARGUMENT);
        }
        assert(rp_close(game) == RP_OK);
    }
    RPGame explicit_ten = 0;
    assert(rp_open(argv[1], NULL, NULL, &game) == RP_OK);
    assert(rp_open_with_history(argv[1], NULL, NULL, 10, &explicit_ten) == RP_OK);
    for (int i = 0; i < 650; ++i) {
        assert(rp_step(game) == RP_OK);
        assert(rp_step(explicit_ten) == RP_OK);
    }
    uint64_t old_first, old_last;
    assert(rp_export_bounds(game, &old_first, &old_last) == RP_OK);
    assert(rp_export_bounds(explicit_ten, &first, &last) == RP_OK);
    assert(old_first == first && old_last == last && last == 650);
    assert(last - first + 1 == 598);
    assert(rp_close(explicit_ten) == RP_OK && rp_close(game) == RP_OK);
    puts("Legacy and explicit 10-second windows retained the same 598 of 650 frames.");
    for (int i = 0; i < 12; ++i) {
        assert(rp_open(argv[1], NULL, NULL, &game) == RP_OK);
        assert(rp_save_difference(game, NULL) == RP_ARGUMENT);
        assert(rp_save_difference(game, argv[2]) == RP_BUSY);
        assert(rp_status(game, NULL) == RP_ARGUMENT);
        assert(rp_status(game, &state) == RP_OK);
        assert(state.manual && !state.frame && !state.running && !state.buttons);
        assert(rp_capture(game, &image) == RP_NOT_READY);
        assert(rp_export_bounds(game, NULL, &last) == RP_ARGUMENT);
        assert(rp_export_bounds(game, &first, &last) == RP_NOT_READY);
        assert(rp_export_replay(game, argv[3], selection, 1) == RP_NOT_READY);
        assert(rp_run(game, 2) == RP_ARGUMENT);
        assert(rp_input(game, 0x81) == RP_OK);
        assert(rp_step(game) == RP_OK);
        assert(rp_status(game, &state) == RP_OK && state.frame == 1 && state.buttons == 0x81);
        assert(rp_capture(game, &image) == RP_OK);
        if (i == 0) {
            int16_t pcm[8193] = {[2] = 123, [8192] = 456};
            size_t written = 99;
            assert(rp_audio_hz() == 48000);
            assert(rp_drain_audio(game, NULL, 2, &written) == RP_ARGUMENT);
            assert(rp_drain_audio(game, pcm, 2, NULL) == RP_ARGUMENT);
            assert(rp_drain_audio(game, pcm, 1, &written) == RP_ARGUMENT);
            assert(written == 99);
            assert(rp_drain_audio(game, pcm, 3, &written) == RP_OK);
            assert(written == 2 && pcm[2] == 123);
            assert(rp_drain_audio(game, pcm, 8192, &written) == RP_OK);
            assert(written > 0 && written % 2 == 0 && pcm[8192] == 456);
            assert(rp_drain_audio(game, pcm, 8192, &written) == RP_OK && !written);
            assert(rp_drain_audio(image, pcm, 2, &written) == RP_CLOSED);
            assert(rp_export_replay(game, NULL, selection, 1) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], NULL, 1) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], selection, 0) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], selection, SIZE_MAX) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], &selection[1], 1) == RP_ARGUMENT);
            assert(rp_input(game, 0) == RP_OK);
            assert(rp_step(game) == RP_OK && rp_step(game) == RP_OK);
            assert(rp_export_bounds(game, &first, &last) == RP_OK && first == 1 && last == 3);
            assert(rp_export_replay(game, argv[3], (uint64_t[]){1, 1}, 2) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], (uint64_t[]){3, 1}, 2) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], (uint64_t[]){0}, 1) == RP_ARGUMENT);
            assert(rp_export_replay(game, argv[3], selection, 2) == RP_OK);
            assert(rp_export_replay(game, argv[3], selection, 1) == RP_FILE);
            assert(rp_status(game, &state) == RP_OK && !state.running && state.frame == 3);
            assert(rp_run(game, 1) == RP_OK);
            assert(rp_export_bounds(game, &first, &last) == RP_BUSY);
            assert(rp_export_replay(game, argv[3], selection, 1) == RP_BUSY);
        }
        assert(rp_release(game) == RP_CLOSED && rp_close(image) == RP_CLOSED);
        assert(rp_close(game) == RP_OK && rp_close(game) == RP_CLOSED);
        assert(rp_save_difference(game, argv[2]) == RP_CLOSED);
        assert(rp_export_replay(game, argv[3], selection, 1) == RP_CLOSED);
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
