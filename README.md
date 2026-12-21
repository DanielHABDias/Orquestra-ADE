# Orquestra ADE

O Orquestra ADE é um ambiente de desenvolvimento centrado em agentes de IA (*Agentic Development Environment*) para Linux. Em vez de organizar o trabalho por chats soltos, o app mantém uma conversa contínua e memória própria para cada agente.

O assistente principal, **Atlas** por padrão, conversa com você e pode delegar tarefas aos agentes locais que você criar. Cada agente tem nome, instruções, modelo e permissões próprios. Trocar o nome, o avatar ou a conexão não apaga o histórico.

## Estado do projeto

O MVP está em desenvolvimento. Nesta versão, você pode:

- Personalizar o assistente e criar agentes com instruções, avatar, modelo e permissões individuais.
- Conversar com um modelo local via `llama.cpp`, acompanhar a resposta conforme ela chega e cancelar a geração.
- Retomar conversas e recuperar lembranças com busca textual em SQLite e, opcionalmente, embeddings locais.
- Delegar tarefas a agentes locais. O agente delegado responde em texto e não executa ferramentas durante a delegação.
- Usar ferramentas para ler arquivos em pastas autorizadas, pesquisar na web, listar ou abrir aplicativos e capturar a tela em X11. Quando solicitadas pela IA, a abertura de aplicativos e a captura exigem confirmação.

Claude, Codex e OpenCode já podem ser selecionados nos perfis, mas **a execução e a autenticação externas ainda não estão integradas**. A seleção não aciona um modelo local no lugar do provedor. Skills podem ser vinculadas ao perfil, mas ainda não são carregadas. Voz, interpretação de capturas e controle de mouse e teclado não fazem parte deste MVP.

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

- [Arquitetura e decisões](docs/architecture.md), incluindo os padrões estudados no OpenBot e no OpenCode.
- [Agentes, ferramentas e permissões](docs/agents-and-tools.md).
- [Modelos locais e memória semântica](docs/local-ai.md).
- [Identidade visual e personagens](docs/design.md).
