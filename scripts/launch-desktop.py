#!/usr/bin/env python3
"""Launch the installed desktop app, preparing its existing local model files when available."""
import argparse, fcntl, json, os, signal, subprocess, time, urllib.request
from pathlib import Path

def healthy(port):
    try:
        with urllib.request.urlopen(f'http://127.0.0.1:{port}/health', timeout=0.5) as response:
            return response.status == 200
    except OSError:
        return False

def _ensure_models(repo):
    runtime = repo / 'work/local-ai'
    server = Path(os.environ.get('ORQUESTRA_LLAMA_SERVER', str(runtime / 'llama-b13565/llama-server')))
    if not server.is_file():
        return
    runtime.mkdir(parents=True, exist_ok=True)
    records_path = runtime / 'owned-processes.json'
    try:
        records = json.loads(records_path.read_text())
    except (OSError, ValueError):
        records = {}
    configurations = [(8087, Path(os.environ.get('ORQUESTRA_MODEL', str(runtime / 'models/qwen2.5-1.5b-instruct-q4_k_m.gguf'))), ['-c', '8192', '-t', '4', '--alias', 'orquestra-local']), (8088, Path(os.environ.get('ORQUESTRA_EMBEDDING_MODEL', str(runtime / 'models/Qwen3-Embedding-0.6B-Q8_0.gguf'))), ['--embedding', '--pooling', 'last', '-c', '2048', '-t', '2', '--alias', 'orquestra-memory'])]
    for port, model, extra in configurations:
        if healthy(port) or not model.is_file():
            continue
        with (runtime / f'runtime-{port}.log').open('a') as log:
            process = subprocess.Popen([str(server), '-m', str(model), '--host', '127.0.0.1', '--port', str(port), '-ngl', '0', '--parallel', '1', *extra], cwd=repo, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
        records[str(port)] = {'pid': process.pid, 'server': str(server), 'model': str(model)}
        records_path.write_text(json.dumps(records, indent=2))
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline and process.poll() is None:
            if healthy(port):
                break
            time.sleep(0.15)

def ensure_models(repo):
    runtime = repo / 'work/local-ai'
    runtime.mkdir(parents=True, exist_ok=True)
    with (runtime / 'startup.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        _ensure_models(repo)

def stop_models(repo):
    path = repo / 'work/local-ai/owned-processes.json'
    try:
        records = json.loads(path.read_text())
    except (OSError, ValueError):
        return
    for record in records.values():
        pid = record['pid']
        try:
            command = Path(f'/proc/{pid}/cmdline').read_bytes().split(b'\x00')
            if record['server'].encode() in command and record['model'].encode() in command:
                os.kill(pid, signal.SIGTERM)
        except (OSError, KeyError):
            pass
    path.write_text('{}\n')
if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument('--binary', type=Path)
    parser.add_argument('--models-only', action='store_true')
    parser.add_argument('--stop-models', action='store_true')
    args = parser.parse_args()
    if args.stop_models:
        stop_models(args.repo)
    else:
        if os.environ.get('ORQUESTRA_AUTO_MODELS', '1') != '0':
            ensure_models(args.repo)
        if not args.models_only:
            binary = args.binary or args.repo / 'src-tauri/target/debug/orquestra-ade'
            os.execv(str(binary), [str(binary)])
