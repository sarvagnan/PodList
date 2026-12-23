#pragma once

#include <stdint.h>

// The streaming renderer keeps its contract beside its Rust source.
#include "../../../../../packages/audio/include/podlist_render.h"

typedef struct PLAudio PLAudio;
// Only mono and stereo PCM. One instance per stream, owned by the render thread.
PLAudio *pl_create(int rate, int channels);
int pl_channels(const PLAudio *audio);
void pl_destroy(PLAudio *audio);
void pl_reset(PLAudio *audio);
// A null right channel denotes interleaved samples. No allocation or locking.
void pl_render(PLAudio *audio, float *left, float *right, int frames,
               int normalize, int speech, int mono, int boost);
void pl_render_i16(PLAudio *audio, int16_t *samples, int frames,
                   int normalize, int speech, int mono);

// Silence timing. One 10 ms decision per window. Flags are quiet=1, drop=2, onset=4.
typedef struct { double floor, quiet; } PLDetector;
int pl_window(PLDetector *state, double rms, double peak, int strength);
double pl_analyze(PLAudio *audio, const float *left, const float *right, int frames,
                  double start, int strength);
double pl_onset(const PLAudio *audio);
double pl_since(const PLAudio *audio);
// Seconds throughout. Up to 64 initialized timestamps. Negative means no replay.
double pl_resume(double elapsed, double paused, double position, double floor,
                 const double *boundaries, int count);

// Off-thread only. Input holds 4096 interleaved float samples. The output
// holds pl_scan_finish() gains, ten per second, until pl_scan_destroy().
typedef struct PLScan PLScan;
PLScan *pl_scan_create(int rate, int channels);
void pl_scan_destroy(PLScan *scan);
float *pl_scan_input(PLScan *scan);
int pl_scan_push(PLScan *scan, uintptr_t samples);
uintptr_t pl_scan_finish(PLScan *scan);
const float *pl_scan_gains(PLScan *scan);
void pl_gain(PLAudio *audio, float from, float to, int frames);
