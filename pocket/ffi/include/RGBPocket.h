#ifndef RGB_POCKET_H
#define RGB_POCKET_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

// Opaque process-local tokens. Zero is invalid. Serialize owner operations.
// Release each successful result exactly once. A capture outlives its session.
// A call already in progress may finish after a concurrent release.
typedef uint64_t RPGame;
typedef uint64_t RPImage;
enum { RP_OK, RP_ARGUMENT, RP_CLOSED, RP_FILE, RP_ROM, RP_BUSY, RP_NOT_READY,
       RP_REPLAY, RP_FAULT, RP_LIMIT, RP_RGB_BYTES = 160 * 144 * 3 };
typedef struct {
    uint64_t frame, cycle;
    uint8_t buttons, running, manual, replay;
    uint16_t pc;
    uint8_t faulted;
} RPStatus;

// Paths must be valid NUL-terminated UTF-8 strings. Output pointers must be
// aligned, writable and non-overlapping. No caller storage is retained.
// Optional descriptor and private directory may be NULL. The directory
// must not exist. A local game opens paused with an observer endpoint.
int32_t rp_open(const char *rom, const char *descriptor, const char *directory, RPGame *game);
// rp_open defaults to ten seconds. Zero keeps only the latest picture.
uint32_t rp_max_history_seconds(void);
int32_t rp_open_with_history(const char *rom, const char *descriptor, const char *directory,
                             uint32_t history_seconds, RPGame *game);
int32_t rp_close(RPGame game);
// On a live CPU fault rp_status returns RP_FAULT and writes faulted=1,
// the failing PC and the last completed frame (zero before any picture).
// Initialize status to zero before calling. Replay has no live PC.
int32_t rp_status(RPGame game, RPStatus *status);
// Drain on the owner queue, never on a real-time audio callback. Signed
// interleaved L/R PCM at rp_audio_hz(). Capacity and written count int16_t
// samples, not bytes. Supply room for at least two samples. Underflow writes
// only available pairs (possibly zero), overflow drops the oldest pairs.
// Drain a paced replay through zero samples after rp_status reports completion.
// An accelerated replay emits no audio. This operation never advances time.
uint32_t rp_audio_hz(void);
int32_t rp_drain_audio(RPGame game, int16_t *samples, size_t capacity, size_t *written);
int32_t rp_input(RPGame game, uint8_t buttons);
int32_t rp_run(RPGame game, uint8_t running);
int32_t rp_step(RPGame game);
int32_t rp_grant(RPGame game);
int32_t rp_reclaim(RPGame game);
int32_t rp_capture(RPGame game, RPImage *image);
int32_t rp_copy(RPImage image, uint8_t *rgb, size_t capacity, uint64_t *frame);
int32_t rp_release(RPImage image);

// A paused, manually controlled game can export retained frames to a new
// directory. The inclusive bounds describe the available frame numbers.
// Supply count readable, aligned uint64_t values in strictly increasing
// order. The recording ends at the last selection and stores memory hashes.
int32_t rp_export_bounds(RPGame game, uint64_t *first, uint64_t *last);
int32_t rp_export_replay(RPGame game, const char *directory, const uint64_t *frames, size_t count);

// Replay is an isolated read-only game using the same cartridge as source.
// Poll rp_status, close to cancel. RP_REPLAY reports the first mismatch in frame.
int32_t rp_replay(RPGame source, const char *directory, uint8_t paced, RPGame *game);
// After RP_REPLAY, save both observations to a new private file. Returns
// RP_NOT_READY if no checkpoint differed. Never overwrites an existing file.
int32_t rp_save_difference(RPGame game, const char *destination);
#ifdef __cplusplus
}
#endif
#endif
