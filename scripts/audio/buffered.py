"""Host-only prototype. Compare fresh online DSP, buffered PCM and a reopened analysis map."""
import argparse
import array
import hashlib
import json
import math
from pathlib import Path
import statistics
import subprocess
import tempfile

from quality import RESULTS, SECOND, blind_pair, decode, segments, uneven_levels
from verify import RATE, build, meter, render

CRATE = Path(__file__).resolve().parents[2]/'packages/audio'
DRIVER = CRATE/'target/release/examples/buffered'
# Include offsets that aren't detector/decoder boundaries and both sides of level changes.
SEEKS = [round(t*RATE) for t in (1.137, 3.5, 5.13, 7.92, 8, 8.071, 11.3, 13.4, 15.93, 16, 16.173, 21.7)]


def samples(path):
    pcm = array.array('f')
    pcm.frombytes(path.read_bytes())
    assert all(map(math.isfinite, pcm)), path
    return pcm


def run(folder, raw, *args):
    output = subprocess.check_output([DRIVER, *args], cwd=folder, input=raw.tobytes())
    return {k: float(v) for k, v in (x.split('=') for x in output.decode().split())}


def seek_error(restart, continuous, frame):
    # Compare level at the exact same source position. Floor silence at -90 dBFS.
    n = int(.4 * SECOND)
    def energy(data):
        return max(1e-9, sum(x*x for x in data) / n)
    return abs(10*math.log10(energy(restart[:n]) / energy(continuous[2*frame:2*frame+n])))


def compare(lib, case, raw, result, key):
    # A cached map is valid only for the same decoded bytes, format and algorithm.
    identity = hashlib.sha256(b'PL-buffer-v1-48000-stereo-f32le' + raw.tobytes()).hexdigest()
    cache = result/identity
    cache.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        work = Path(td)
        info = run(work, raw, 'analyze')
        data = (work/'analysis.bin').read_bytes()
        assert len(data) == 12*240 and info['immediate_misses'] == RATE
        (cache/'analysis.bin').write_bytes(data)
        (cache/'sha256').write_text(hashlib.sha256(data).hexdigest())
        stream = samples(work/'stream.f32')
        startup = samples(work/'startup.f32')
        # A separate process gets just the map and source, no analyzer history.
        saved = (cache/'analysis.bin').read_bytes()
        if hashlib.sha256(saved).hexdigest() != (cache/'sha256').read_text():
            raise ValueError('Analysis map checksum mismatch')
        (work/'analysis.bin').write_bytes(saved)
        info.update(run(work, raw, 'replay', *map(str, SEEKS)))
        mapped = samples(work/'reopened.f32')
        trimmed = samples(work/'trimmed.f32')
        assert len(raw) == len(mapped) == len(startup) and mapped == stream
        assert len(mapped)-len(trimmed) == int(info['balanced_ms'])*SECOND//1000
        assert 0 <= info['gentle_ms'] <= info['balanced_ms'] <= info['aggressive_ms']
        current, cpu = render(lib, raw, frames=RATE//10)
        info['online_cpu_us'] = round(cpu*1e6)
        # Same 100 ms callback schedule as the prototype's startup simulation.
        assert startup[:SECOND] == current[:SECOND]
        for name, pcm in [('current', current), ('buffered', mapped), ('startup', startup), ('trimmed', trimmed)]:
            level, peak = meter(pcm)
            assert peak <= -1, (case, name, peak)
            info[name] = dict(lufs=level, peak=peak)
        errors = []
        for frame in SEEKS:
            online = render(lib, raw[2*frame:2*frame+RATE], frames=RATE//10)[0]
            cached = samples(work/f'seek-{frame}.f32')
            assert len(cached) == len(online)
            errors.append([frame/RATE, seek_error(online,current,frame), seek_error(cached,mapped,frame)])
        info['seeks'] = errors
        for name, pcm in [('current', current), ('buffered', mapped)]:
            info[name]['segments'] = segments(pcm)
            # Measure both sides of each imposed level change. This also catches
            # the cost of reducing gain too early near the end of quiet speech.
            info[name]['transitions'] = [
                meter(pcm[i*SECOND:(i+1)*SECOND])[0] for i in (7, 8, 15, 16)
            ]
        print(case, 'LUFS', info['current']['lufs'], '->', info['buffered']['lufs'],
              'seek MAE dB', *(round(statistics.mean(row[j] for row in errors),4) for j in (1,2)),
              'segments', info['current']['segments'], info['buffered']['segments'],
              'trim ms', info['balanced_ms'], 'replay', info['resume'], flush=True)
        if key is not None:
            pair = len(key)+1
            key[pair] = dict(case=case, **blind_pair(result,pair,[('current', current),('buffered',mapped)]))
        assert 12 <= info['resume'] <= 23.5
        return dict(case=case, identity=identity, **info)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('recordings', nargs='+', type=Path)
    parser.add_argument('--offset', type=float, default=48)
    parser.add_argument('--listen', action='store_true', help='also create level-matched blind pairs')
    args = parser.parse_args()
    subprocess.run(['cargo','+stable','build','--locked','--release','--features',
                    'buffered-prototype','--example','buffered'], cwd=CRATE, check=True)
    RESULTS.mkdir(parents=True,exist_ok=True)
    result = Path(tempfile.mkdtemp(prefix='buffer-prototype-',dir=RESULTS))
    print(result, flush=True)
    key = {} if args.listen else None
    report = []
    with tempfile.TemporaryDirectory() as td:
        lib, _ = build(Path(td))
        for i, path in enumerate(args.recordings,1):
            original = decode(path, args.offset)
            for label, raw in [('original', original), ('uneven', uneven_levels(original))]:
                report.append(compare(lib, f'{i}-{label}', raw, result, key))
    (result/'measurements.json').write_text(json.dumps(report,indent=2)+'\n')
    if key:
        (result/'reveal.json').write_text(json.dumps(key,indent=2)+'\n')
        (result/'listen.m3u8').write_text(''.join(f'{p.name}\n' for p in sorted(result.glob('*.wav'))))
        (result/'ratings.csv').write_text('Pair,Steadier level,More natural,Preferred,Time and notes\n'
                                          + ''.join(f'{i},,,,\n' for i in key))


if __name__ == '__main__':
    main()
