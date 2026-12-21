#!/usr/bin/env bash
set -euo pipefail
orquestra_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
orquestra_server="${ORQUESTRA_LLAMA_SERVER:-$orquestra_root/work/local-ai/llama-b13565/llama-server}"
orquestra_model="${ORQUESTRA_MODEL:-$orquestra_root/work/local-ai/models/qwen2.5-1.5b-instruct-q4_k_m.gguf}"
if [[ ! -x "$orquestra_server" || ! -f "$orquestra_model" ]]; then
  echo 'Runtime/modelo local ausente. Consulte docs/local-ai.md para preparar os arquivos.' >&2
  exit 1
fi
exec "$orquestra_server" -m "$orquestra_model" --host 127.0.0.1 --port 8087 -c 8192 -t 4 -ngl 0 --alias orquestra-local --parallel 1
