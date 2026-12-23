# Runs after voiceprint.py: one sample of the owner in, one voiceprint out.
import json
import sys

audio = np.frombuffer(sys.stdin.buffer.read(), "<i2").astype(np.float32) / 32768
if speech_seconds(audio) < 1.5:
    print("null")
else:
    print(json.dumps([round(float(v), 6) for v in voiceprint(voice_model(sys.argv[1]), audio)]))
