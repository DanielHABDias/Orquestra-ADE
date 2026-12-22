# Orquestra ADE

O Orquestra ADE é um ambiente de desenvolvimento centrado em agentes de IA (*Agentic Development Environment*) para Linux. Em vez de organizar o trabalho por chats soltos, o app mantém uma conversa contínua e memória própria para cada agente.

O assistente principal, **Atlas** por padrão, conversa com você e pode delegar tarefas aos agentes locais que você criar. Cada agente tem nome, instruções, modelo e permissões próprios. Trocar o nome, o avatar ou a conexão não apaga o histórico.

## O que dá para fazer

- Pedir ao Atlas para agir no computador: abrir e operar aplicativos, ler a tela, controlar som e mídia, criar lembretes e pesquisar na internet com fontes.
- Falar com ele por ditado ou no modo mãos livres, com a palavra “Atlas”.
- Criar agentes com personalidade em `AGENTS.md`, skills importadas, modelo próprio e memória separada.
- Delegar tarefas com `@Nome`, reunir vários agentes na mesma pergunta e acompanhar os subagentes de cada líder no painel Equipe.
- Montar fluxos em que a saída de um agente entra no próximo, e rotinas com horário.
- Usar modelo local, Claude pela assinatura, NVIDIA NIM, ChatGPT pelo Codex CLI ou APIs com chave própria.

Ações sensíveis e envio de conteúdo pessoal pedem confirmação. O controle de janelas exige X11. Veja [Atlas, agentes e equipe](docs/assistente.md) e o que falta validar no [handoff](HANDOFF.md).

## Rodar no Linux

Você precisa de Node.js 22.12+ (na série 22) ou 24+, npm, Rust estável e os [pré-requisitos do Tauri para Linux](https://v2.tauri.app/start/prerequisites/#linux).

```bash
git clone https://github.com/DanielHABDias/Orquestra-ADE.git
cd Orquestra-ADE
npm ci
npm run desktop
```

Para usar a IA local, prepare o binário `llama-server` e os modelos conforme [Modelos locais](docs/local-ai.md). O repositório não inclui esses arquivos e o aplicativo não os baixa automaticamente.

```bash
# Em um terminal: servidor de conversa (127.0.0.1:8087)
bash scripts/run-local-model.sh

# Em outro terminal: encoder opcional de memória (127.0.0.1:8088)
bash scripts/run-memory-model.sh
```

Sem o encoder, a busca textual continua funcionando. A inferência local não exige conta nem chave de API. Ferramentas de internet só funcionam com a permissão correspondente e precisam de rede.

### Instalar um atalho local

O atalho abre o app sem depender do servidor de desenvolvimento. A instalação é por usuário, sem `sudo`. Esses scripts auxiliares usam Python 3; o aplicativo roda em Rust e Vue.

```bash
npm run tauri -- build --debug --no-bundle
python3 scripts/install-desktop.py
```

O launcher pode manter os modelos em segundo plano. Para parar apenas os processos que ele iniciou, use `python3 scripts/launch-desktop.py --stop-models`.

## Arquitetura e dados

A interface usa **Vue 3 e TypeScript**. O backend em **Rust** coordena a geração, valida permissões e persiste os dados. O **Tauri 2** conecta as duas partes e usa o WebKitGTK no Linux, sem Electron.

| Caminho | Responsabilidade |
| --- | --- |
| `src/` | Interface, perfis de agentes e chat |
| `src-tauri/` | Integração com modelos, ferramentas, permissões, delegação e memória |
| `scripts/` | Inicialização dos modelos, instalação local e teste da janela |
| `docs/` | Decisões de arquitetura, referências e guias |

Perfis, mensagens, lembranças e embeddings ficam no SQLite local, por padrão em `~/.local/share/com.orquestra.ade/experience.sqlite3`, respeitando o diretório XDG. Use `ORQUESTRA_DATA_DIR` para isolar os dados de teste. Bancos, backups, modelos e arquivos de trabalho ficam fora do Git.

## Validação

```bash
npm run build
npm test
npm run test:rust
cargo fmt --manifest-path src-tauri/Cargo.toml --check
```

Para testar a janela real, prepare Python 3, `tauri-driver` e `WebKitWebDriver`, gere o binário de depuração com `npm run tauri -- build --debug --no-bundle` e execute `python3 scripts/smoke-desktop.py`. O teste usa um banco temporário, separado do histórico pessoal.

## Documentação

- [Atlas, agentes e equipe](docs/assistente.md).
- [Arquitetura e decisões](docs/architecture.md), incluindo os padrões estudados no OpenBot e no OpenCode.
- [Agentes, ferramentas e permissões](docs/agents-and-tools.md).
- [Modelos locais e memória semântica](docs/local-ai.md).
- [Identidade visual e personagens](docs/design.md).
