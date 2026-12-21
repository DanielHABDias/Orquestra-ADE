#!/usr/bin/env bash
set -euo pipefail
orquestra_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
orquestra_server="${ORQUESTRA_LLAMA_SERVER:-$orquestra_root/work/local-ai/llama-b13565/llama-server}"
orquestra_model="${ORQUESTRA_EMBEDDING_MODEL:-$orquestra_root/work/local-ai/models/Qwen3-Embedding-0.6B-Q8_0.gguf}"
if [[ ! -x "$orquestra_server" || ! -f "$orquestra_model" ]]; then
 echo 'Encoder local ausente. Consulte docs/local-ai.md.' >&2
 exit 1
fi
exec "$orquestra_server" -m "$orquestra_model" --host 127.0.0.1 --port 8088 --embedding --pooling last -c 2048 -t 2 -ngl 0 --alias orquestra-memory --parallel 1
