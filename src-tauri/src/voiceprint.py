# Whose voice is it? Ported from OpenUltron 655b514d (voice_id.py, Apache-2.0).
# WeSpeaker ResNet34, VoxCeleb, CC BY 4.0. The features are 80 Kaldi-style log-mel bands.
import numpy as np


def fbank(audio):
    mel = lambda f: 1127.0 * np.log(1.0 + np.asarray(f) / 700.0)
    edges = np.linspace(mel(20.0), mel(8000), 82)
    bins = mel(np.arange(256) * 16000 / 512)
    low, mid, high = edges[:-2, None], edges[1:-1, None], edges[2:, None]
    bank = np.maximum(0.0, np.minimum((bins - low) / (mid - low), (high - bins) / (high - mid)))
    x = audio.astype(np.float64) * 32768.0
    n = 1 + (len(x) - 400) // 160
    frames = x[np.arange(400)[None, :] + 160 * np.arange(n)[:, None]]
    frames -= frames.mean(axis=1, keepdims=True)
    frames[:, 1:] -= 0.97 * frames[:, :-1].copy()
    frames[:, 0] *= 0.03
    window = (0.5 - 0.5 * np.cos(2 * np.pi * np.arange(400) / 399)) ** 0.85
    power = np.abs(np.fft.rfft(frames * window, 512)) ** 2
    feats = np.log(np.maximum(power[:, :256] @ bank.T, 1.19e-7))
    return (feats - feats.mean(axis=0)).astype(np.float32)


def voice_model(path):
    import onnxruntime as ort

    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    return ort.InferenceSession(path, options, providers=["CPUExecutionProvider"])


def voiceprint(model, audio):
    out = model.run(None, {"feats": fbank(audio)[None]})[0][0]
    return out / np.linalg.norm(out)


def speech_seconds(audio):
    """Seconds of real voice. Judging the silence around a short word would refuse the owner."""
    frames = audio[: len(audio) // 320 * 320].reshape(-1, 320)
    if not len(frames):
        return 0.0
    rms = np.sqrt((frames.astype(np.float64) ** 2).mean(axis=1))
    return float((rms > 0.15 * rms.max()).sum() * 0.02) if rms.max() > 0.002 else 0.0


