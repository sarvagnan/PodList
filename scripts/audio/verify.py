"""Compare the native PCM paths with FFmpeg's independent loudness meter.

Run with python3 scripts/audio/verify.py. No network, device or saved audio.
"""
import array
import ctypes as c
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

SRC = Path(__file__).resolve().parents[2] / 'apps/apple/Sources/PodListAudio'
RATE = 48000


def meter(data):
    result = subprocess.run([
        'ffmpeg', '-hide_banner', '-nostdin', '-nostats', '-f', 'f32le', '-ar', str(RATE),
        '-ac', '2', '-i', '-', '-af', 'ebur128=peak=true:framelog=verbose', '-f', 'null', '-'
    ], input=data.tobytes(), capture_output=True, check=True)
    summary = result.stderr.decode().split('Summary:')[-1]
    return tuple(float(re.search(label + r':\s*(\S+)', summary).group(1)) for label in ('I', 'Peak'))


def render(lib, raw, normalize=1, speech=0, mono=0, boost=0, integer=False, frames=2048, planar=False):
    a = lib.pl_create(RATE, 2)
    assert a
    try:
        if planar:
            left, right = raw[::2], raw[1::2]
            start = time.process_time()
            for i in range(0, len(left), frames):
                lib.pl_render(a, left.buffer_info()[0] + i * left.itemsize,
                              right.buffer_info()[0] + i * right.itemsize,
                              min(frames, len(left) - i), normalize, speech, mono, boost)
            result = array.array('f', raw)
            result[::2], result[1::2] = left, right
            return result, time.process_time() - start
        if integer:
            data = raw[:] if raw.typecode == 'h' else array.array('h', (int(x * 32767) for x in raw))
            render_block = lib.pl_render_i16
            args = (normalize, speech, mono)
        else:
            data = array.array('f', raw)
            render_block = lib.pl_render
            args = (normalize, speech, mono, boost)
        address = data.buffer_info()[0]
        start = time.process_time()
        for i in range(0, len(data), 2*frames):
            ptr = address + i * data.itemsize
            n = min(2*frames, len(data)-i)//2
            if integer:
                render_block(a, ptr, n, *args)
            else:
                render_block(a, ptr, None, n, *args)
        cpu = time.process_time() - start
        if integer:
            data = array.array('f', (x / 32768 for x in data))
        return data, cpu
    finally:
        lib.pl_destroy(a)


def configure(lib):
    lib.pl_create.restype = c.c_void_p
    lib.pl_destroy.argtypes = [c.c_void_p]
    lib.pl_render.argtypes = [c.c_void_p]*3 + [c.c_int]*5
    lib.pl_render_i16.argtypes = [c.c_void_p]*2 + [c.c_int]*4


def verify(lib):
    print('fixture       in LUFS / dBTP    out LUFS / dBTP    render CPU ms/s')
    for name, level in [('quiet', -26), ('balanced', -16), ('loud', -8),
                        ('transient', -26), ('silence', -math.inf)]:
        amp = 10**(level/20)
        raw = array.array('f', (amp*math.sin(math.tau*1000*(i//2)/RATE) for i in range(2*RATE))) * 12
        if name == 'transient':
            raw[12*RATE] = .995
        out, cpu = render(lib, raw)
        before = meter(raw)
        after = meter(out)
        print(f'{name:12} {before[0]:6.1f} / {before[1]:5.1f}    {after[0]:7.1f} / {after[1]:5.1f}    {cpu*1000/12:6.2f}')
        assert after[1] <= -1
        if name == 'silence':
            assert not any(out)
        else:
            assert abs(after[0]+16) <= 1.0
        if name == 'quiet':
            assert out == render(lib, raw, boost=1)[0]
            assert abs(meter(render(lib, raw, integer=True)[0])[0]-after[0]) <= .1
    for left, right in [(.2, 0), (0, .2), (.2, .2), (.9, .85)]:
        raw = array.array('f', [left, right])*RATE
        for speech in (0, 1, 2):
            out, _ = render(lib, raw, 0, speech, 1)
            assert abs(out[-1]-out[-2]) < .0001
            assert .01 < out[-1] <= .801
            if not speech and left+right < 1:
                assert abs(out[-1]-(left+right)/2) < .0001
    print('Stereo, mono, speech, no double gain and PCM16 checks passed.')


def speech_check(lib, path):
    source = array.array('f')
    source.frombytes(subprocess.check_output([
        'ffmpeg', '-v', 'error', '-nostdin', '-i', path, '-t', '20',
        '-ar', str(RATE), '-ac', '2', '-f', 'f32le', '-'
    ]))
    original = meter(source)
    assert original[0] > -60, "Need audible speech"
    for target in (-26, -16, -12):
        scale = 10**(min(target-original[0], -1-original[1])/20)
        raw = array.array('f', (x * scale for x in source)) * 2
        results = [meter(raw)]
        fixed = array.array('f', (min(1, max(-1, x*1.9952623)) for x in raw))
        results.append(meter(fixed))
        for strength in (0, 1, 2):
            output, _ = render(lib, raw, speech=strength)
            measured = meter(output)
            assert measured[1] <= -1, measured
            results.append(measured)
        print('speech (input, +6 dB, normalized, with Light, with Strong)', results)


def compare(lib, reference, tmp):
    raw = array.array('f')
    for i in range(4*RATE):
        v = 0 if RATE <= i < 3*RATE else 0.15 * math.sin(i*0.1)
        raw.extend((0, v))
    raw[2*RATE-1] = .998
    raw[6*RATE] = -.99
    for integer in (False, True):
        for fx in ((1, 0, 0), (0, 1, 0), (1, 2, 1), (0, 0, 1)):
            measured = render(lib, raw, *fx, integer=integer, frames=128)[0]
            expected = render(reference, raw, *fx, integer=integer, frames=128)[0]
            delta = max(abs(a-b) for a,b in zip(measured, expected, strict=True))
            assert delta <= (1/32768 if integer else .000001), (fx, integer, delta)
    source, target = tmp/'input.f32', tmp/'output.f32'
    source.write_bytes(raw.tobytes())
    subprocess.run(['node', str(Path(__file__).with_name('verify-worklet.mjs')), source, target], check=True)
    wasm = array.array('f')
    wasm.frombytes(target.read_bytes())
    native = render(lib, raw, 1, 2, 1, frames=128)[0]
    delta = max(abs(a-b) for a,b in zip(wasm,native,strict=True))
    assert delta < .00001, delta
    print('C reference vs Rust float and PCM16 passed. Native vs worklet max sample difference:',delta)


def build(tmp):
    ref = tmp/'reference.so'
    lib = tmp/'effects.so'
    scripts = Path(__file__).resolve().parent
    subprocess.run(['cc', '-std=c11', '-O3', '-Wall', '-Werror', '-fPIC', '-shared',
                    '-I'+str(SRC/'include'), scripts/'reference/PodListAudio.c', '-lm', '-o', ref], check=True)
    subprocess.run(['rustc', '+stable', '--edition=2021', '--crate-type', 'cdylib',
                    '-C', 'opt-level=3', '-C', 'panic=abort',
                    scripts.parents[1]/'packages/audio/src/lib.rs', '-o', lib], check=True)
    processor, reference = c.CDLL(str(lib)), c.CDLL(str(ref))
    configure(processor)
    configure(reference)
    return processor, reference


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        processor, reference = build(tmp)
        compare(processor, reference, tmp)
        verify(processor)
        if len(sys.argv) > 1:
            speech_check(processor, sys.argv[1])
