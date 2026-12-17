#pragma once

#include <stdint.h>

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
