"""Offline reference metrics. See scripts/audio/compare.py for the pinned environment."""

import hashlib
import io
import pickletools
from pathlib import Path

import numpy as np
from scipy import signal
from verify import RATE

START, STOP = 4 * RATE, 20 * RATE
MAX_LAG = 4500


def align(reference, candidate):
    """One lag for both ears, retaining the exact same source frames."""
    if reference.shape != candidate.shape or reference.shape != (RATE * 24, 2):
        raise ValueError("Expected two full 24 s stereo excerpts")
    ref = reference[START:STOP].astype(np.float64)
    search = candidate[START - MAX_LAG : STOP + MAX_LAG].astype(np.float64)
    # Pool channel correlations instead of downmixing away out-of-phase audio.
    scores = sum(
        signal.correlate(y, x, mode="valid", method="fft")
        for x, y in zip(ref.T, search.T, strict=True)
    )
    power = np.r_[0.0, np.cumsum(np.sum(search**2, axis=1))]
    energy = power[len(ref) :] - power[: -len(ref)]
    scores /= np.sqrt(np.maximum(energy * np.sum(ref**2), 1e-24))
    center = int(scores.argmax())
    lag = center - MAX_LAG
    if abs(lag) == MAX_LAG or not scores[center] >= 0.5:
        raise ValueError("Ambiguous or out-of-range alignment")
    out = search[center : center + len(ref)]
    scale = float(np.sum(ref * out) / np.sum(out * out))
    return (
        ref,
        out * scale,
        {
            "lag_samples": lag,
            "correlation": float(scores[center]),
            "stereo_gain": scale,
        },
    )


def bark(reference, matched):
    """Bark spectral loss, reference-masked magnitude error and high-band loss.

    Diagnostic, following FLAME's comparison methodology. No bitrate inference.
    """
    n = 2048
    hz = np.fft.rfftfreq(n, 1 / RATE)
    bands = 13 * np.arctan(0.00076 * hz) + 3.5 * np.arctan((hz / 7500) ** 2)
    edges = np.linspace(0, 24.5, 49)
    index = np.searchsorted(edges, bands, side="right") - 1
    bank = (index == np.arange(48)[:, None]).astype(float)
    fc = (bank @ hz) / bank.sum(axis=1)
    z = (edges[1:] + edges[:-1]) / 2
    khz = np.maximum(fc, 20) / 1000
    floor = 3.64 * khz**-0.8 - 6.5 * np.exp(-0.6 * (khz - 3.3) ** 2) + 0.001 * khz**4
    threshold = n / 4 * 10 ** ((floor - 92) / 10)
    distance = z[:, None] - z
    spreading = 10 ** (np.minimum(-12 * distance, 27 * distance) / 10)
    spreading /= spreading.sum(axis=1, keepdims=True)
    window = np.hanning(n + 1)[:-1]

    def transform(x):
        frames = np.lib.stride_tricks.sliding_window_view(x, n)[:: n // 2]
        return np.abs(np.fft.rfft(frames * window, axis=1))

    results = []
    for left, right in zip(reference.T, matched.T, strict=True):
        src, dst = transform(left), transform(right)
        a, b = (src**2) @ bank.T, (dst**2) @ bank.T
        active = (a > 10 * threshold).any(axis=1)
        if not active.any():
            continue
        eligible = (a > 10 * threshold) & active[:, None]
        delta = 10 * np.log10((a + 1e-15) / (b + 1e-15))
        mask = 0.1 * (a @ spreading.T) + threshold
        error = (src - dst) ** 2 @ bank.T
        row = {
            "magnitude_nmr_db": float(
                10 * np.log10(1e-12 + (error[active] / mask[active]).mean())
            )
        }
        for name, low, high in [
            ("lsd_db", 0, 20000),
            ("voice_lsd_db", 1000, 5000),
            ("treble_lsd_db", 5000, 20000),
        ]:
            cells = eligible & (fc >= low) & (fc < high)
            if cells.any():
                row[name] = float(np.sqrt(np.mean(np.clip(delta[cells], -30, 30) ** 2)))
        cells = eligible & (fc >= 8000) & (fc < 16000)
        if cells.any():
            row["treble_loss_pct"] = float(100 * np.mean(delta[cells] > 6))
        results.append(row)
    if not results:
        raise ValueError("No active frames")
    return {
        k: float(np.mean([r[k] for r in results if k in r]))
        for k in sorted(set().union(*results))
    }


def cdpam_weights(path):
    # PyTorch weights-only rejects Python 2's textual INT opcode. Replace only
    # that opcode in the verified 0.0.6 archive with its binary equivalent.
    # Never unpickle executable metadata or accept an external model.
    raw = path.read_bytes()
    if (
        hashlib.sha256(raw).hexdigest()
        != "453c8b6edee1a94f0120236156436ff28fe4d8d884485e4a67695c8e8570bdfe"
    ):
        raise ValueError("Unexpected CDPAM checkpoint")
    f = io.BytesIO(raw)
    for _ in range(3):
        list(pickletools.genops(f))
    fixed = io.BytesIO()
    last = 0
    for opcode, arg, pos in pickletools.genops(f):
        if opcode.name == "INT":
            fixed.write(raw[last:pos])
            fixed.write(b"\x8a\x08" + arg.to_bytes(8, "little", signed=True))
            last = f.tell()
    fixed.write(memoryview(raw)[last:])
    fixed.seek(0)
    return fixed


class Models:
    def __init__(self):
        import cdpam
        import torch
        from cdpam.models import FINnet
        from visqol import VisqolApi

        torch.set_num_threads(2)
        self.api = VisqolApi()
        self.api.create(mode="audio")
        self.net = FINnet(
            encoder_layers=16, encoder_filters=64, input_size=512, classif_dp=0.05
        )
        weights = (
            Path(cdpam.__file__).parent
            / "CDPAM_trained/scratchJNDdefault_best_model.pth"
        )
        state = torch.load(
            cdpam_weights(weights), map_location="cpu", weights_only=True
        )
        self.net.load_state_dict(state["state"])
        self.device = "mps" if torch.backends.mps.is_available() else "cpu"
        self.net.to(self.device).eval()
        self.previous = None
        self.embedding = None

    def compare(self, reference, matched):
        import soxr
        import torch

        # One common attenuation for both inputs prevents integer conversion clipping.
        headroom = max(1.0, np.max(np.abs(reference)), np.max(np.abs(matched)))
        x, y = [np.rint(v * (32767 / headroom)) / 32768 for v in (reference, matched)]
        if np.array_equal(x[:, 0], x[:, 1]) and np.array_equal(y[:, 0], y[:, 1]):
            x, y = x[:, :1], y[:, :1]
        scores = [
            self.api.measure_from_arrays(a, b, sample_rate=RATE).moslqo
            for a, b in zip(x.T, y.T, strict=True)
            if np.any(a)
        ]

        def embedding(z):
            pcm = soxr.resample(z, RATE, 22050).T.reshape(-1, 4 * 22050)
            samples = torch.from_numpy((pcm * 32768).astype("f")).unsqueeze(1)
            return torch.nn.functional.normalize(
                torch.cat(
                    [
                        self.net.base_encoder(chunk.to(self.device))[1]
                        for chunk in samples.split(2)
                    ]
                ),
                dim=1,
            )

        with torch.no_grad():
            if not np.array_equal(self.previous, x):
                self.embedding = embedding(x)
                self.previous = x
            distance = self.net.model_dist(self.embedding, embedding(y)).mean().item()
        return {
            "visqol_audio": float(np.mean(scores)),
            "cdpam_x1000": 1000 * distance,
            "model_attenuation_db": float(-20 * np.log10(headroom)),
        }
