import sys

import numpy as np
from faster_whisper import WhisperModel

model = WhisperModel(sys.argv[1], device="cpu", compute_type="int8", cpu_threads=4, local_files_only=True)
pcm = sys.stdin.buffer.read()
audio = np.frombuffer(pcm[:len(pcm) - len(pcm) % 2], dtype="<i2").astype(np.float32)
if not audio.size or np.max(np.abs(audio)) < 32:
    sys.exit(0)


segments, _ = model.transcribe(audio / 32768, language='pt', beam_size=1, temperature=0.0, condition_on_previous_text=False, without_timestamps=True)
print(" ".join(segment.text.strip() for segment in segments))
