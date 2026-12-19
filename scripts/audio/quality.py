"""Offline waveform regression tests. Optional local recordings stay in test-results/."""
import argparse
import array
import ctypes as c
import json
import math
from pathlib import Path
import random
import subprocess
import tempfile
import wave

from verify import RATE, build, meter, render

RESULTS = Path(__file__).resolve().parents[2] / 'test-results/audio'
SECOND = 2 * RATE  # interleaved stereo samples


def plot(folder, name, pcm):
    # Identical axes and amplitude scales across files. Preserve both channels.
    folder.mkdir(parents=True, exist_ok=True)
    for kind, graph in [
        ('wave', 'showwavespic=s=1200x360:split_channels=1:filter=peak:colors=RoyalBlue|SeaGreen'),
        ('spectrum', 'showspectrumpic=s=1200x512:mode=separate:legend=0:scale=log'),
    ]:
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-y', '-f', 'f32le',
                        '-ar', str(RATE), '-ac', '2', '-i', '-', '-filter_complex', graph,
                        '-frames:v', '1', '-update', '1', str(folder / f'{name}-{kind}.png')],
                       input=pcm.tobytes(), check=True)


def check(ok, case, details, before, after):
    if ok:
        return
    folder = RESULTS / 'failures' / case
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'failure.txt').write_text(str(details) + '\n')
    plot(folder, 'before', before)
    plot(folder, 'after', after)
    raise AssertionError(f'{case}: {details} (see {folder})')


def tone(hz, amplitude, seconds=1):
    period = array.array('f', (amplitude * math.sin(math.tau * hz * (i // 2) / RATE)
                               for i in range(SECOND)))
    return period * seconds


def rms(samples):
    return math.sqrt(math.fsum(x*x for x in samples) / len(samples))


def gain(before, after):
    return 20 * math.log10(max(rms(after), 1e-12) / rms(before))


def speech(lib):
    # A whole number of cycles after settling. Project out both phases of the
    # fundamental, leaving harmonics, modulation and noise in the residual.
    rng = random.Random(890)
    noise = array.array('f', (rng.uniform(-.002, .002) for _ in range(SECOND)))
    previous = 0
    for strength in (1, 2):
        response = {}
        worst = 0
        for hz in (80, 1000, 3000, 10000):
            raw = tone(hz, .06)
            output, _ = render(lib, raw, 0, strength)
            y = output[RATE::2]
            response[hz] = gain(raw[RATE::2], y)
            w = math.tau * hz / RATE
            a = 2 * sum(v * math.sin(w*i) for i, v in enumerate(y)) / len(y)
            b = 2 * sum(v * math.cos(w*i) for i, v in enumerate(y)) / len(y)
            residual = [v - a*math.sin(w*i) - b*math.cos(w*i) for i, v in enumerate(y)]
            distortion = rms(residual) / max(rms(y), 1e-12)
            worst = max(worst, distortion)
            check(distortion < .005, f'distortion-{strength}-{hz}', distortion, raw, output)
        presence = response[1000] - response[80]
        check(presence > previous + 1 and response[3000] > response[10000],
              f'response-{strength}', response, raw, output)
        previous = presence
        out, _ = render(lib, noise, 0, strength)
        lift = gain(noise, out)
        check(lift < (3, 5)[strength-1], f'noise-{strength}', lift, noise, out)
        print(f'Speech {strength}: 1 kHz vs 80 Hz {presence:+.2f} dB, noise {lift:+.2f} dB, '
              f'worst residual {worst:.3%}')


def levels(lib):
    # A continuous stream, no reset between quiet speaker, loud break and return.
    length = 10
    raw = tone(500, .055, length) + tone(1000, .50, length) + tone(500, .055, length)
    out, _ = render(lib, raw)
    span = SECOND * length
    levels = [meter(out[end-2*SECOND:end])[0] for end in range(span, len(out)+1, span)]
    peak = meter(out)[1]
    check(all(abs(v+16) <= 1.5 for v in levels) and peak <= -1, 'levels',
          (levels, peak), raw, out)
    print(f'Quiet / loud / quiet final 2 s: {levels} LUFS, peak {peak} dBTP')


def save_pcm(path, pcm):
    with wave.open(str(path), 'wb') as f:
        f.setparams((2, 2, RATE, 0, 'NONE', 'uncompressed'))
        f.writeframes(pcm.tobytes())


def quantize(raw):
    return array.array('h', (max(-32768, min(32767, round(x*32768))) for x in raw))


def parity(lib, tmp, raw, case, trim='off', export=None):
    # Start on the same signed 16-bit grid so input quantization cannot bias
    # adaptive gain. Keep decoder blocks identical for the block peak limiter.
    pcm = quantize(raw)
    aligned = array.array('f', (x/32768 for x in pcm))
    native = render(lib, aligned, 1, 2, 1, frames=128, planar=True)[0]
    android = render(lib, pcm, 1, 2, 1, integer=True, frames=128)[0]
    source, target = tmp/'input.f32', tmp/'worklet.f32'
    source.write_bytes(aligned.tobytes())
    subprocess.run(['node', Path(__file__).with_name('verify-worklet.mjs'), source, target, trim],
                   check=True, stdout=subprocess.DEVNULL)
    web = array.array('f')
    web.frombytes(target.read_bytes())
    for name, output, tolerance in [('pcm16', android, 1/32768), ('web', web, 1e-5)]:
        delta = max((abs(a-b) for a, b in zip(native, output)), default=math.inf)
        check(len(output) == len(native) and all(map(math.isfinite, output))
              and all(map(math.isfinite, native)) and delta <= tolerance,
              f'{case}-{name}', (len(native), len(output), delta), native, output)
        print(f'{case} vs {name}: maximum sample error {delta:.7f}')
    if export:
        export.mkdir(exist_ok=True)
        save_pcm(export / f'{case}.wav', pcm)
        (export / f'{case}.f32').write_bytes(web.tobytes())
    return json.loads((tmp/'worklet.f32.json').read_text())


def timing(lib, tmp):
    lib.pl_reset.argtypes = [c.c_void_p]
    lib.pl_reset.restype = None
    lib.pl_analyze.argtypes = [c.c_void_p]*3 + [c.c_int, c.c_double, c.c_int]
    lib.pl_onset.argtypes = [c.c_void_p]
    lib.pl_resume.argtypes = [c.c_double]*4 + [c.POINTER(c.c_double), c.c_int]
    lib.pl_analyze.restype = lib.pl_onset.restype = lib.pl_resume.restype = c.c_double
    raw = tone(800, .04) + tone(73, .0007, 2) + tone(6700, .009)
    raw[::2] = array.array('f', [0]) * (len(raw)//2)  # only the right side has speech
    for strength, (name, factor, start) in enumerate([
        ('gentle', 1.5, 1.56), ('balanced', 2, 1.37), ('aggressive', 3, 1.25)
    ], 1):
        events = parity(lib, tmp, raw, name, name)
        handle = lib.pl_create(RATE, 2)
        assert handle
        try:
            rates = [lib.pl_analyze(handle, raw.buffer_info()[0] + 2*i*raw.itemsize,
                                    None, 128, i/RATE, strength)
                     for i in range(0, len(raw)//2, 128)]
            onset = c.c_double(lib.pl_onset(handle))
            lib.pl_reset(handle)
            check(lib.pl_onset(handle) < 0, name+'-reset', 'stale onset after seek', raw, raw)
        finally:
            lib.pl_destroy(handle)
        quantum = 128 / RATE
        expected = [factor if start <= (i+1)*quantum < 3.01 else 1.0 for i in range(len(rates))]
        web = [1.0] * len(rates)
        for event in events:
            frame = round(event['at']/quantum)
            web[frame:] = [event['factor']] * (len(web)-frame)
        # Both clients may change rate only for the quiet portion. The first
        # voiced 10 ms window returns to normal and reports the onset.
        starts = [event['at'] for event in events if event['speechStart']]
        ok = rates == expected == web and len(starts) == 1 and abs(starts[0] - 3.01) <= quantum
        if not ok:
            # Left = native, right = Web. A plateau shows an accelerated region.
            def trace(left, right):
                return array.array('f', (v/3 for a, b in zip(left, right) for _ in range(128)
                                         for v in (a, b)))
            check(False, name+'-timing', events, trace(expected, expected), trace(rates, web))
        for elapsed, paused, position, floor, wanted in [
            (9, 4.8, 4.8, 0, -1), (15, 4.8, 4.8, 0, 2.92), (60, 8, 8, 0, 2.92),
            (601, 13, 13, 3, 3), (60, 8, 9, 0, -1),
        ]:
            actual = lib.pl_resume(elapsed, paused, position, floor, c.byref(onset), 1)
            check(abs(actual-wanted) < 1/RATE, name+'-resume', (onset.value, actual, wanted),
                  raw, raw[max(0, round(actual*RATE))*2:] or raw)


def decode(path, offset):
    raw = array.array('f')
    raw.frombytes(subprocess.check_output([
        'ffmpeg', '-v', 'error', '-nostdin', '-protocol_whitelist', 'file,pipe',
        '-ss', str(offset), '-i', str(path.resolve(strict=True)), '-t', '24',
        '-ar', str(RATE), '-ac', '2', '-f', 'f32le', '-'
    ]))
    if len(raw) != 24*SECOND or meter(raw)[0] < -55 or not all(map(math.isfinite, raw)):
        raise ValueError(f'Expected 24 seconds of audible, finite audio at {offset}s in {path.name}')
    return raw


def blind_pair(folder, number, choices):
    # Use a single conservative target for both stimuli. Never clip to match.
    items = [(label, pcm, *meter(pcm)) for label, pcm in choices]
    random.SystemRandom().shuffle(items)
    target = min(-20, *(lufs - peak - 2 for _, _, lufs, peak in items))
    key = {}
    measured = []
    for letter, (label, pcm, lufs, _) in zip('AB', items, strict=True):
        factor = 10**((target-lufs)/20)
        scaled = array.array('h', (round(x * factor * 32767) for x in pcm))
        actual = array.array('f', (x/32768 for x in scaled))
        measured.append(meter(actual))
        save_pcm(folder / f'{number:02}-{letter}.wav', scaled)
        key[letter] = label
    check(abs(measured[0][0]-measured[1][0]) <= .2 and max(p for _, p in measured) <= -1,
          f'match-{number}', measured, choices[0][1], choices[1][1])
    print(f'Pair {number}: A/B {measured} (LUFS, dBTP)')
    return key


def segments(samples):
    return [meter(samples[(s-2)*SECOND:s*SECOND])[0] for s in (8, 16, 24)]


def uneven_levels(raw):
    # Simulate two unequal mic levels and a louder break without adding
    # discontinuities at the level changes. Keep the original for speech.
    varied = array.array('f', raw)
    for start, end in ((0, 8), (16, 24)):
        for j in range(start*RATE, end*RATE):
            fade = min(1, (j-start*RATE)/960, (end*RATE-1-j)/960)
            varied[2*j] *= 1 - .8*fade
            varied[2*j+1] *= 1 - .8*fade
    return varied


def listen(lib, tmp, files, offset):
    RESULTS.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix='listening-', dir=RESULTS))
    (folder/'adapters'/'originals').mkdir(parents=True)
    key = {}
    rows = ['Pair,Clearer words (A/B/tie),Less fatigue (A/B/tie),Preferred (A/B/tie),Time and notes']
    for i, path in enumerate(files, 1):
        raw = decode(path, offset)
        # The quiet detector needs the original levels, including soft consonants.
        save_pcm(folder/'adapters'/'originals'/f'recording-{i}.wav', quantize(raw))
        actual = render(lib, raw)[0]
        original, processed = meter(raw), meter(actual)
        print(f'Recording {i}: unmodified source {original} -> normalized {processed} (LUFS, dBTP)')
        check(processed[1] <= -1 and all(map(math.isfinite, actual)),
              f'recording-{i}-normalization', processed, raw, actual)
        # Allow headroom for the platform adapters' different limiter block sizes.
        headroom = .08 / max(abs(x) for x in raw)
        parity(lib, tmp, array.array('f', (x*headroom for x in raw)), f'recording-{i}',
               export=folder/'adapters')
        varied = uneven_levels(raw)
        normalized = render(lib, varied)[0]
        before, after = segments(varied), segments(normalized)
        print(f'Recording {i}: simulated level changes, last 2 s {before} -> {after} LUFS')
        check(meter(normalized)[1] <= -1, f'recording-{i}-peak', after, varied, normalized)
        light = render(lib, raw, 0, 1)[0]
        strong = render(lib, raw, 0, 2)[0]
        for choices in [
            [('original', raw), ('enhance light', light)],
            [('enhance light', light), ('enhance strong', strong)],
            [('uneven original', varied), ('normalized', normalized)],
        ]:
            number = len(key) + 1
            key[number] = dict(source=path.name, offset=offset, **blind_pair(folder, number, choices))
            rows.append(f'{number},,,,')
    (folder / 'ratings.csv').write_text('\n'.join(rows)+'\n')
    (folder / 'listen.m3u8').write_text(''.join(f'{p.name}\n' for p in sorted(folder.glob('*.wav'))))
    (folder / 'reveal.json').write_text(json.dumps(key, indent=2)+'\n')
    print(f'Listen at fixed volume. Fill in ratings.csv before opening reveal.json in {folder}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('recordings', nargs='*', type=Path, help='local files for blind A/B pairs')
    parser.add_argument('--offset', type=float, default=0, help='seconds to skip in each file')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        processor, _ = build(tmp)
        speech(processor)
        levels(processor)
        timing(processor, tmp)
        if args.recordings:
            listen(processor, tmp, args.recordings, args.offset)
