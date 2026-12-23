"""Natural offline voice: one line of text in, sound out, one "done <id>" line back. Exits when idle.

Runs a Piper voice (faber, pt-BR) with onnxruntime. Phonemes come from the system's espeak-ng.
Lines are JSON: {"id": 1, "text": ...} speaks, {"stop": true} cuts everything short.
"""
import ctypes
import json
import os
import queue
import re
import subprocess
import sys
import threading
import unicodedata

import numpy as np
import onnxruntime as ort

options = ort.SessionOptions()
options.intra_op_num_threads = 3
session = ort.InferenceSession(sys.argv[1], options, providers=["CPUExecutionProvider"])
config = json.load(open(sys.argv[1] + ".json"))
ids, rate, tune = config["phoneme_id_map"], config["audio"]["sample_rate"], config["inference"]
clusters = {a + b for a, b in config.get("vowel_clusters", [])}
espeak = ctypes.CDLL("libespeak-ng.so.1")
espeak.espeak_TextToPhonemes.restype = ctypes.c_char_p
if espeak.espeak_Initialize(2, 0, None, 0) < 0 or espeak.espeak_SetVoiceByName(config["espeak"]["voice"].encode()):
    sys.exit(1)


def phonemes(text):
    out = ""
    # The clause marks give the voice its pauses and tone, and espeak drops them.
    for clause, mark in re.findall(r"([^.!?,:;…]*(?:[.,:](?=\w)[^.!?,:;…]*)*)([.!?,:;…]*)", text):
        if clause.strip():
            left = ctypes.c_char_p(clause.strip().encode())
            while left.value:
                part = espeak.espeak_TextToPhonemes(ctypes.byref(left), 1, 2)
                out += re.sub(r"\([^)]*\)", "", (part or b"").decode()) + " "
            out = out.rstrip()
        if mark:
            out += {"…": "."}.get(mark[0], mark[0]) + " "
    return unicodedata.normalize("NFD", out.strip())


def sound(text):
    line, sequence, i = phonemes(text), [*ids["^"], *ids["_"]], 0
    while i < len(line):
        size = 2 if line[i:i + 2] in clusters else 1
        if found := ids.get(line[i:i + size]):
            sequence += [*found, *ids["_"]]
        i += size
    sequence += ids["$"]
    audio = session.run(None, {
        "input": np.array([sequence], np.int64),
        "input_lengths": np.array([len(sequence)], np.int64),
        "scales": np.array([tune["noise_scale"], tune["length_scale"], tune["noise_w"]], np.float32),
    })[0].squeeze()
    audio = audio / max(0.01, float(np.abs(audio).max())) * 0.85
    pause = np.zeros(int(rate * 0.12), np.float32)
    return (np.concatenate([audio, pause]) * 32767).astype("<i2").tobytes()


lines, player, cut = queue.Queue(), None, 0
lock = threading.Lock()


def read():
    global cut
    for line in sys.stdin:
        order = json.loads(line)
        if order.get("stop"):
            with lock:
                cut += 1
                if player:
                    player.kill()
        else:
            lines.put((cut, order["id"], order["text"]))
    if player:
        player.kill()
    os._exit(0)  # The app is gone.


threading.Thread(target=read, daemon=True).start()
while True:
    try:
        turn, name, text = lines.get(timeout=600)
    except queue.Empty:
        break
    try:
        wav = sound(text) if turn == cut else b""
        with lock:
            if wav and turn == cut:
                player = subprocess.Popen(["aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", str(rate), "-c", "1"],
                                          stdin=subprocess.PIPE, stderr=subprocess.DEVNULL)
        if player:
            try:
                player.communicate(wav)
            except OSError:
                pass
        done = not player or player.returncode in (0, -9)
    except Exception:
        done = False
    player = None
    print("done" if done else "failed", name, flush=True)
