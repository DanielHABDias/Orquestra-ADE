# Modelos locais

## Política do assistente principal

O principal tem nome e personagem personalizáveis, com memória pertencente à sua identidade estável, não ao provedor. Somente IAs gratuitas, com preferência pelo computador local. A fila de APIs gratuitas ainda é um contrato de domínio, sem adaptadores externos ativos. O chat gratuito de um serviço não implica API gratuita; a [API oficial DeepSeek possui preços](https://www.deepseek.com/en/platform/) e não foi cadastrada como fallback gratuito.

Agentes têm configuração de conexão própria. Claude/Opus, Codex e OpenCode podem ser configurados no perfil, mas ainda não são executados sem integração e autenticação. Nenhum modelo local é usado silenciosamente para simular esses serviços.

## Chat

- Runtime [llama.cpp b13565](https://github.com/ggml-org/llama.cpp/releases/tag/b13565), binário Ubuntu x64 CPU.
- Modelo oficial [Qwen2.5-1.5B-Instruct-GGUF](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF), Q4_K_M, cerca de 1,1 GB em disco.
- Quatro threads, contexto atual 8192, uma execução por vez, sem GPU, alias `orquestra-local`, porta 8087.
- Arquivos em `work/local-ai/llama-b13565/` e `work/local-ai/models/`, fora do Git.
- `scripts/run-local-model.sh` permite `ORQUESTRA_LLAMA_SERVER` e `ORQUESTRA_MODEL`.

No primeiro teste deste PC (Ryzen 5 5500, 16 GB, Radeon RX 580 não utilizada), uma amostra curta com contexto 4096 levou 1,275 s para 64 tokens de entrada e 23 de saída, aproximadamente 35,8 tokens/s na geração e 1,7 GiB de memória residente. Com o contexto ampliado para ferramentas, o processo foi observado perto de 2 GiB. Isso não é benchmark de tarefas longas nem avaliação de qualidade.

## Embeddings

- Modelo oficial [Qwen3-Embedding-0.6B-GGUF](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF), Q8_0, aproximadamente 610 MB em disco.
- CPU com duas threads, contexto 2048, pooling `last`, alias `orquestra-memory`, porta 8088.
- Vetores de 1024 dimensões, persistidos no SQLite por agente e versão do encoder.
- Duas entradas curtas geraram vetores em aproximadamente 0,17 s no teste inicial. Memória residente do processo observada perto de 860 MiB.
- `scripts/run-memory-model.sh` permite `ORQUESTRA_EMBEDDING_MODEL` e `ORQUESTRA_LLAMA_SERVER`.

O encoder não é o modelo de conversa. Trocar o modelo de conversa ou nome/avatar do agente mantém a memória e o índice. Se o encoder for substituído, atualize o identificador em `embedding.rs` e reindexe, em vez de misturar vetores incompatíveis.

## Inicialização pelos atalhos

`launch-desktop.py` usa somente arquivos locais já preparados, verifica as portas e inicia runtimes ausentes em segundo plano antes de abrir a janela. Não baixa modelos nem instala serviço de sistema. A inicialização usa um lock para evitar servidores duplicados. Logs e PIDs pertencentes ao launcher ficam em `work/local-ai/`, fora do Git.

`--stop-models` encerra somente PIDs registrados pelo launcher cujos comandos ainda correspondam ao runtime e modelo esperados. Servidores iniciados manualmente nos terminais são encerrados nesses terminais. `ORQUESTRA_AUTO_MODELS=0` desativa a preparação automática.

## Verificação real

O smoke nativo exercita personalização, criação de agente, persistência após reiniciar, isolamento de memória, arquivo de teste lido por uma ferramenta real, lembrança recuperada por significado, confirmação antes de abrir aplicativo, delegação local e pesquisa/leitura de internet. Ele usa uma experiência temporária separada do banco pessoal. Veja `work/smoke-agents/report.json` após executar o teste.


## Anexos e ditado

O seletor de arquivos autoriza somente o anexo escolhido no turno. A conversa
local lê TXT, MD, CSV, JSON e LOG em UTF-8, extrai texto das primeiras cinco
páginas de PDF com `pdftotext` e extrai texto de PNG e JPEG com Tesseract
(`por+eng`). O limite é 4 MB por arquivo e 5.000 caracteres extraídos. A
extração OCR não descreve elementos visuais. O app guarda o nome do anexo no
histórico e processa o texto no modelo local com ferramentas desabilitadas
nesse turno.

O ditado usa FFmpeg, a entrada padrão PulseAudio ou PipeWire e o modelo
multilíngue Faster Whisper. Na pasta de instalação do usuário
(`$XDG_DATA_HOME/orquestra-ade`, ou `~/.local/share/orquestra-ade`), coloque um
ambiente Python em `speech-venv` com `faster-whisper==1.2.1` e o modelo
CTranslate2 em `speech-model`. O diretório do modelo deve conter
`model.bin`, configuração e tokenizer. O app abre o microfone ao clicar em
Gravar áudio e devolve texto editável ao parar, ou ao atingir 60 segundos.
O áudio temporário é local e a inferência usa os pesos já presentes.
