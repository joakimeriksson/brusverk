"""Overview spectrograms of whole recordings, one row each, to find the calls worth transcribing.

  python -I tools/animals/overview.py out.png fmax[:nfft] file.wav[@start[:dur]] ...

Recordings are untrusted data: read only as WAV samples."""
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

out, fmax_arg, specs = sys.argv[1], sys.argv[2], sys.argv[3:]
fmax, _, nfft_arg = fmax_arg.partition(":")
fmax = float(fmax)
fig, axes = plt.subplots(len(specs), 1, figsize=(22, 2.6 * len(specs)), squeeze=False)
for ax, spec in zip(axes[:, 0], specs):
    path, _, rng = spec.partition("@")
    sr, x = wf.read(path)
    x = x.astype(np.float32)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = rng.partition(":")
    a = float(a or 0)
    x = x[int(a * sr):]
    if d:
        x = x[: int(float(d) * sr)]
    nfft = int(nfft_arg) if nfft_arg else (4096 if fmax <= 3000 else 1024)
    f, t, s = ss.spectrogram(x, sr, nperseg=nfft, noverlap=nfft * 3 // 4)
    k = f <= fmax
    db = 10 * np.log10(s[k] + 1e-12)
    ax.pcolormesh(t + a, f[k], db, vmin=db.max() - 70, vmax=db.max(), shading="auto", cmap="magma")
    ax.set_title(spec.split("/")[-1], fontsize=9, loc="left")
plt.tight_layout()
plt.savefig(out, dpi=60)
