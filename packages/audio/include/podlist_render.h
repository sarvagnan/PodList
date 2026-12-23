#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Trim Silence, effects and speed on one PCM stream. See ../RENDER.md for the
// loop, and for what the host must turn off so that no stage runs twice.
// Calls on one handle must not overlap. Only create and destroy allocate or
// free. A null handle is ignored and reads as 0.
typedef struct PLStream PLStream;

// 8000 to 192000 Hz, 1 or 2 channels. NULL for anything else.
PLStream *pl_stream_create(int32_t rate, int32_t channels);
void pl_stream_destroy(PLStream *stream);
int32_t pl_stream_channels(const PLStream *stream);

// Discard held audio and continue from this source time in seconds. Keeps the
// settings below. For a start, a seek or a flush, not for a speed change.
void pl_stream_reset(PLStream *stream, double position);

// These apply to audio not yet processed. Speed is 0.5 to 3 and starts at 1.
void pl_stream_speed(PLStream *stream, double speed);
// 1 gentle, 2 balanced, 3 aggressive. 0, the default, is off.
void pl_stream_trim(PLStream *stream, int32_t strength);
// As in pl_render. All off by default.
void pl_stream_effects(PLStream *stream, int32_t normalize, int32_t speech,
                       int32_t mono, int32_t boost);

// Returns the frames taken, fewer than offered while output waits to be read.
// A null right channel denotes interleaved samples.
int32_t pl_stream_write(PLStream *stream, const float *left, const float *right,
                        int32_t frames);
int32_t pl_stream_write_i16(PLStream *stream, const int16_t *samples, int32_t frames);

// Call once after the last write, then read the rest.
void pl_stream_finish(PLStream *stream);

// Returns the frames written, up to `frames`, or 0 when it needs input or has
// ended. They play the source evenly from source[0] to source[1] seconds.
// `source` may be null. A removed pause is a gap between two reads.
int32_t pl_stream_read(PLStream *stream, float *left, float *right, int32_t frames,
                       double *source);
int32_t pl_stream_read_i16(PLStream *stream, int16_t *samples, int32_t frames,
                           double *source);

// Output frames ready to read.
int32_t pl_stream_waiting(const PLStream *stream);
// Source seconds of the next frame to read, or where the last one ended.
double pl_stream_position(const PLStream *stream);
// Finished, with all output read.
int32_t pl_stream_ended(const PLStream *stream);

#ifdef __cplusplus
}
#endif
