#!/usr/bin/env python3
"""Downloads the two optional voice models of the call and checks them by hash.

- Natural voice: Piper "faber", pt-BR, dataset CC0 (rhasspy/piper-voices).
- Owner's voice: WeSpeaker ResNet34, VoxCeleb, CC BY 4.0.
"""
import hashlib
import os
import urllib.request
from pathlib import Path

ROOT = Path(os.environ.get('XDG_DATA_HOME', Path.home() / '.local/share')) / 'orquestra-ade'
PIPER = 'https://huggingface.co/rhasspy/piper-voices/resolve/97f2183611472245675bc257b5849a85ad0e853e/pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx'
FILES = [
    ('voice/faber.onnx', PIPER, '75e913eb463db0b6ac7ddf68d3e4c9ac19ace36dc3b710a81039b448352b8ffc'),
    ('voice/faber.onnx.json', PIPER + '.json', '6b6801319e5a70aa4d75c63343515f55d1cd671ecd1ac511586bc16216812261'),
    ('voice/owner.onnx', 'https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34-LM/resolve/main/voxceleb_resnet34_LM.onnx',
     '7bb2f06e9df17cdf1ef14ee8a15ab08ed28e8d0ef5054ee135741560df2ec068'),
]


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


for name, url, expected in FILES:
    path = ROOT / name
    if path.is_file() and digest(path) == expected:
        print('Já instalado:', path)
        continue
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + '.part')
    with urllib.request.urlopen(url, timeout=60) as r, part.open('wb') as f:
        while chunk := r.read(1 << 20):
            f.write(chunk)
    if (found := digest(part)) != expected:
        part.unlink()
        raise SystemExit(f'{name}: o arquivo baixado não confere ({found}). Nada foi instalado.')
    part.replace(path)
    print('Instalado:', path)
