#include "PodListAudio.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>

#define SLICE 256
#define PI 3.141592653589793
#define HISTORY 30

typedef struct { double b0, b1, b2, a1, a2, x1, x2, y1, y2; } Filter;

struct PLAudio {
    int rate, channels, count, cursor;
    Filter shelf[2], highpass[2];
    double energy, history[HISTORY], gain, target, slew, release, limiter;
    float low[2], high[2], envelope, lowAlpha, highAlpha, attack, decay;
    float kernel[3][12], prior[2][11];
    float mix, clarity, smooth;
};

static double filter(Filter *f, double x) {
    double y = x*f->b0 + f->x1*f->b1 + f->x2*f->b2 - f->y1*f->a1 - f->y2*f->a2;
    f->x2 = f->x1; f->x1 = x; f->y2 = f->y1; f->y1 = y;
    return y;
}

void pl_reset(PLAudio *a) {
    if (!a) return;
    int rate = a->rate, channels = a->channels;
    memset(a, 0, sizeof *a);
    a->rate = rate; a->channels = channels;
    a->gain = a->target = a->limiter = 1;
    a->slew = 1 - exp(-1.0 / (rate * .32));
    a->release = 1 - exp(-1.0 / (rate * .12));
    a->smooth = 1 - exp(-1.0 / (rate * .008));
    a->lowAlpha = 1 - exp(-2 * PI * 220 / rate);
    a->highAlpha = 1 - exp(-2 * PI * 4200 / rate);
    a->attack = 1 - exp(-1.0 / (rate * .004));
    a->decay = 1 - exp(-1.0 / (rate * .15));

    // K weighting. Bilinear-transform both sections for the decoder's sample rate.
    double k = tan(PI * 1681.974450955533 / rate), q = .7071752369554196;
    double h = pow(10, 3.999843853973347 / 20), b = pow(h, .4996667741545416);
    double d = 1 + k/q + k*k;
    a->shelf[0] = a->shelf[1] = (Filter){(h+b*k/q+k*k)/d, 2*(k*k-h)/d,
        (h-b*k/q+k*k)/d, 2*(k*k-1)/d, (1-k/q+k*k)/d, 0,0,0,0};
    k = tan(PI * 38.13547087602444 / rate); q = .5003270373238773;
    d = 1 + k/q + k*k;
    a->highpass[0] = a->highpass[1] = (Filter){1,-2,1, 2*(k*k-1)/d,
        (1-k/q+k*k)/d, 0,0,0,0};
    // Three fractional phases plus the sample itself give a 4x peak estimate.
    for (int p = 0; p < 3; ++p) {
        double total = 0;
        for (int j = 0; j < 12; ++j) {
            double t = PI * (j - 5 - (p+1)*.25);
            double w = sin(t)/t * (.5 + .5*cos(t/6));
            a->kernel[p][j] = w; total += w;
        }
        for (int j = 0; j < 12; ++j) a->kernel[p][j] /= total;
    }
}

PLAudio *pl_create(int rate, int channels) {
    if (rate < 8000 || rate > 192000 || channels < 1 || channels > 2) return NULL;
    PLAudio *a = calloc(1, sizeof *a);
    if (a) { a->rate = rate; a->channels = channels; pl_reset(a); }
    return a;
}

void pl_destroy(PLAudio *a) { free(a); }

// Use active 100 ms windows only. Hold gain through gaps instead of chasing noise.
static void measure(PLAudio *a) {
    double energy = a->energy / a->count;
    a->count = 0; a->energy = 0;
    if (energy < 0.00002) return;
    a->history[a->cursor++ % HISTORY] = energy;
    if (a->cursor == HISTORY) a->cursor = 0;
    double sum = 0, max = 0;
    int n = 0;
    for (int i = 0; i < HISTORY; ++i) max = fmax(max, a->history[i]);
    for (int i = 0; i < HISTORY; ++i) {
        if (a->history[i] < max * .05) continue;
        sum += a->history[i]; ++n;
    }
    double lufs = -0.691 + 10 * log10(sum/n);
    double db = -16 - lufs;
    a->target = fabs(db) < 1 ? 1 : pow(10, fmin(12, fmax(-18, db))/20);
}

static void block(PLAudio *a, float *l, float *r, int n, int normalize, int speech, int mono, int boost) {
    float buf[2][SLICE + 11];
    int ch = a->channels;
    for (int c = 0; c < ch; ++c) memcpy(buf[c], a->prior[c], sizeof a->prior[c]);
    for (int i = 0; i < n; ++i) {
        float x[2] = {l[r ? i : i*ch], 0};
        if (ch == 2) x[1] = r ? r[i] : l[2*i+1];
        a->mix += a->smooth * (mono - a->mix);
        a->clarity += a->smooth * (speech - a->clarity);
        float mid = .5f*(x[0] + x[1]), peak = 0;
        for (int c = 0; c < ch; ++c) {
            if (ch == 2) x[c] += (mid - x[c]) * a->mix;
            a->low[c] += a->lowAlpha * (x[c] - a->low[c]);
            a->high[c] += a->highAlpha * (x[c] - a->high[c]);
            // Broad presence lift and low-end cut. Leave sibilants above the band alone.
            x[c] += a->clarity * (.16f*(a->high[c]-a->low[c]) - .12f*a->low[c]);
            peak = fmaxf(peak, fabsf(x[c]));
        }
        a->envelope += (peak > a->envelope ? a->attack : a->decay)*(peak - a->envelope);
        float comp = 1 + a->clarity * fmaxf(-.25f, fminf(.30f, (.19f-a->envelope)*1.3f));
        a->gain += a->slew * ((normalize ? a->target : 1) - a->gain);
        for (int c = 0; c < ch; ++c) {
            double value = x[c]*comp;
            double weighted = filter(&a->highpass[c], filter(&a->shelf[c], value));
            a->energy += weighted*weighted;
            buf[c][i+11] = value * a->gain * (boost && !normalize ? 1.9952623 : 1);
        }
        if (++a->count >= a->rate/10) measure(a);
    }
    // The whole slice is available before writing any output. Limit both channels
    // together. Keep history across slices so the interpolator sees boundary peaks.
    float peak = 0;
    for (int c = 0; c < ch; ++c) {
        memcpy(a->prior[c], buf[c]+n, sizeof a->prior[c]);
        for (int i = 0; i < n; ++i) {
            peak = fmaxf(peak, fabsf(buf[c][i+11]));
            for (int p = 0; p < 3; ++p) {
                float v = 0;
                for (int j = 0; j < 12; ++j) v += a->kernel[p][j]*buf[c][i+j];
                peak = fmaxf(peak, fabsf(v));
            }
        }
    }
    double ceiling = peak > .80f ? .80/peak : 1;
    a->limiter = fmin(a->limiter, ceiling);
    for (int i = 0; i < n; ++i) {
        a->limiter += a->release*(ceiling - a->limiter);
        l[r ? i : i*ch] = buf[0][i+11]*a->limiter;
        if (ch == 2) {
            if (r) r[i] = buf[1][i+11]*a->limiter;
            else l[2*i+1] = buf[1][i+11]*a->limiter;
        }
    }
}

void pl_render(PLAudio *a, float *l, float *r, int frames, int normalize, int speech, int mono, int boost) {
    if (!a || !l) return;
    for (int i = 0; i < frames; i += SLICE) {
        int n = frames-i > SLICE ? SLICE : frames-i;
        block(a, l + (r ? i : i*a->channels), r ? r+i : NULL, n, normalize, speech, mono, boost);
    }
}

void pl_render_i16(PLAudio *a, int16_t *samples, int frames, int normalize, int speech, int mono) {
    if (!a) return;
    float buffer[2*SLICE];
    while (frames > 0) {
        int n = frames > SLICE ? SLICE : frames;
        for (int i = 0; i < n*a->channels; ++i) buffer[i] = samples[i] / 32768.f;
        block(a, buffer, NULL, n, normalize, speech, mono, 0);
        for (int i = 0; i < n*a->channels; ++i) samples[i] = (int16_t)lrintf(buffer[i]*32768.f);
        samples += n*a->channels; frames -= n;
    }
}
