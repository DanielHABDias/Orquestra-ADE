"""Splits microphone PCM into bursts by energy and transcribes each one locally."""
import json
import sys
import time
from collections import deque

import numpy as np
from faster_whisper import WhisperModel

RATE, FRAME = 16000, 480


def say(**event):
    print(json.dumps(event, ensure_ascii=False), flush=True)


# Typical requests as context. Unlike an initial prompt, they do not swallow the wake word.
HINT = "Atlas, abra a calculadora. Atlas, aumente o volume. Atlas, que horas são? Atlas, me lembre."
model = WhisperModel(sys.argv[1], device="cpu", compute_type="int8", cpu_threads=4, local_files_only=True)
say(kind="ready")
before, burst = deque(maxlen=12), []
floor, voiced, quiet, started = 120.0, 0, 0, 0.0
# Time comes from the audio itself: reading falls behind while Whisper works.
origin, frames = None, 0
while True:
    data = sys.stdin.buffer.read(FRAME * 2)
    if len(data) < FRAME * 2:
        break
    if origin is None:
        origin = time.time()
    frames += 1
    now = origin + frames * 0.03
    frame = np.frombuffer(data, dtype="<i2").astype(np.float32)
    level = float(np.sqrt(np.mean(frame * frame)))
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
    if quiet < 27 and len(burst) < 500:
        continue
    audio, ended = np.concatenate(burst) / 32768, now - quiet * 0.03
    burst, voiced = [], 0
    before.clear()
    if ended - started < 0.35:
        say(kind="ready")
        continue
    say(kind="thinking")
    segments, _ = model.transcribe(audio, language="pt", beam_size=5, temperature=0.0, vad_filter=False,
                                   condition_on_previous_text=False, without_timestamps=True, hotwords=HINT)
    text = " ".join(s.text.strip() for s in segments if s.no_speech_prob < 0.7)
    say(kind="text", text=text, start=started, end=ended)
