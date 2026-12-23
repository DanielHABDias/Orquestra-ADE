"""Splits microphone PCM into bursts by energy and transcribes each one locally.

A thread keeps reading while Whisper works, so nothing said meanwhile is lost or late.
"""
import json
import os
import queue
import sys
import threading
import time
from collections import deque

import numpy as np
from faster_whisper import WhisperModel

RATE, FRAME = 16000, 480


def say(**event):
    try:
        print(json.dumps(event, ensure_ascii=False), flush=True)
    except OSError:
        os._exit(0)  # The app is gone: let go of the microphone.


# Typical requests as context. Unlike an initial prompt, they do not swallow the wake word.
# "Sim" stays out: a yes must never come from noise.
HINT = "Atlas, abra a calculadora. Atlas, aumente o volume. Atlas, que horas são? Atlas, me lembre. Pare. Encerrar a chamada."
model = WhisperModel(sys.argv[1], device="cpu", compute_type="int8", cpu_threads=4, local_files_only=True)
bursts = queue.Queue()
# Optional: the owner's voice model and voiceprint. Without them everyone is heard.
owner = None
if len(sys.argv) > 3:
    try:
        owner = voice_model(sys.argv[2]), np.array(json.load(open(sys.argv[3])), np.float32)
    except Exception:
        say(kind="voice_id_failed")


def stranger(audio):
    """True only when there is enough voice to judge and it is clearly someone else."""
    if not owner or speech_seconds(audio) < 0.8:
        return False
    try:
        return float(voiceprint(owner[0], audio) @ owner[1]) < 0.3
    except Exception:
        return False


def split():
    before, burst = deque(maxlen=12), []
    floor, voiced, quiet, started, peak = 120.0, 0, 0, 0.0, 0.0
    origin, frames = None, 0
    while True:
        data = sys.stdin.buffer.read(FRAME * 2)
        if len(data) < FRAME * 2:
            return bursts.put(None)
        if origin is None:
            origin = time.time()
        frames += 1
        now = origin + frames * 0.03
        frame = np.frombuffer(data, dtype="<i2").astype(np.float32)
        level = float(np.sqrt(np.mean(frame * frame)))
        peak = max(peak, level)
        if frames % 4 == 0:
            say(kind="level", level=round(min(1.0, (peak / 6000) ** 0.6), 2))
            peak = 0.0
        loud = level > max(260.0, floor * 3)
        if not burst:
            floor = 0.97 * floor + 0.03 * min(level, 2000.0)
            before.append(frame)
            voiced = voiced + 1 if loud else 0
            if voiced >= 4:
                burst, quiet, started = list(before), 0, now - len(before) * 0.03
                say(kind="hearing")
            continue
        burst.append(frame)
        quiet = 0 if loud else quiet + 1
        if quiet < 27 and len(burst) < 660:
            continue
        ended = now - quiet * 0.03
        audio, burst, voiced = np.concatenate(burst) / 32768, [], 0
        before.clear()
        if ended - started < 0.35:
            say(kind="ready")
        else:
            bursts.put((audio, started, ended))


say(kind="ready")
threading.Thread(target=split, daemon=True).start()
while (item := bursts.get()) is not None:
    audio, started, ended = item
    if stranger(audio):
        say(kind="stranger")
        continue
    say(kind="thinking")
    segments, _ = model.transcribe(audio, language="pt", beam_size=5, temperature=0.0, vad_filter=False,
                                   condition_on_previous_text=False, without_timestamps=True, hotwords=HINT)
    text = " ".join(s.text.strip() for s in segments if s.no_speech_prob < 0.7)
    say(kind="text", text=text, start=started, end=ended)
