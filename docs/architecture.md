# Arquitetura e contexto

## Estado atual

Orquestra ADE: Linux desktop com Tauri 2, Rust e Vue 3/TypeScript, sem Electron. Repositório DanielHABDias/Orquestra-ADE, base inicial 2e4f296f4e5282ff71b11dc3c8e6781490b5fbf9. Referências de estudo mantidas fora do repositório.

Há um principal personalizável, inicialmente Atlas, e agentes criados pelo usuário. O principal usa somente execução gratuita, com prioridade local. Agentes têm conexões/modelos independentes. A aplicação é orientada a agentes: uma conversa contínua e memória própria por identidade, sem navegação por conversas recentes.

## Estado e fronteiras

Perfis, permissões, avatares pessoais, mensagens, atividades, lembranças e vetores pertencem ao SQLite do usuário. Nome/avatar/conexão não determinam o proprietário da memória. A identidade interna do principal permanece compatível com o banco inicial. O esquema atual é v4, com cópia consistente do banco existente antes da migração e rejeição de versões futuras.

Vue exibe uma projeção do agente selecionado. O backend valida perfis, pastas e ferramentas. Operações SQLite/arquivos rodam fora do thread da interface. O runtime assíncrono lê SSE de localhost, transmite deltas por um canal Tauri identificado por runId/sessionId/messageId/sequence e coordena a espera por aprovações. Cancelar remove aprovações pendentes; eventos tardios são rejeitados no frontend.

Memória textual FTS5 e busca semântica são combinadas com orçamento limitado. O encoder local é independente do motor de conversa; vetores incluem o agente e o identificador de modelo/versão. Exclusões removem fontes e índices correspondentes. Turnos são acrescentados por transação e idempotentes por ID, preservando o histórico antigo.

Ferramentas possuem permissões por agente. Arquivos ficam nas raízes autorizadas; web lê HTTPS público; aplicativos são abertos por desktop IDs existentes. Não há shell arbitrário. Abertura de aplicativos e captura solicitadas pela IA aguardam confirmação. Captura atual é X11 e não alimenta um modelo visual. A delegação local usa o perfil e a memória do agente alvo, guardando a resposta nesse agente.

Conectores externos, autenticação de provedores, fallback real de APIs gratuitas, carregamento de skills e controle visual de mouse/teclado continuam pendentes. Não são simulados por outro provedor. Detalhes de uso/limites em agents-and-tools.md e local-ai.md.

## Padrões estudados

Referências clonadas em `~/Downloads/ADR Referências/`, fora do produto, sem modificações. As observações abaixo são de leitura estática desses snapshots; os aplicativos de referência não foram executados.

| Área      | OpenBot                                          | OpenCode                                           | Aplicação na Orquestra                                    |
| --------- | ------------------------------------------------ | -------------------------------------------------- | --------------------------------------------------------- |
| Agentes   | Perfil persistido e contrato comum de cliente    | Modos primary/subagent/all e instruções por agente | Identidade própria, separada da conexão                   |
| Skills    | Instalação, revisão e habilitação por agente     | Registro, descoberta e filtro por permissões       | Referências a skills no agente; execução fica para depois |
| Conexões  | Drivers por motor e contas                       | Provedores/modelos e identidade de conexão         | Contrato único com mock inicial                           |
| Sessões   | Histórico do app separado dos bindings externos  | Sessões filhas, execução e resultado próprios      | Sessão local e execução com IDs diferentes                |
| Streaming | Buffer de deltas com cadências para UI e storage | Texto ao vivo e interrupção coordenada             | Canal tipado, controle de ordem e cancelamento            |

### OpenBot

Snapshot: `9cb54399b7aa1e538d966baaaca9f5242ca95a17`, branch `main`, origem `https://github.com/openbot-hub/openbot.git`.

- [Fronteiras e propriedade de estado](https://github.com/openbot-hub/openbot/blob/9cb54399b7aa1e538d966baaaca9f5242ca95a17/docs/architecture/structure.md).
- [Contrato de cliente](https://github.com/openbot-hub/openbot/blob/9cb54399b7aa1e538d966baaaca9f5242ca95a17/src/backend/agent-client.ts) e `src/backend/provider-drivers.ts`: adaptação de motores sem expor detalhes à UI.
- `packages/contracts/src/ipc-agents.ts`: o perfil ainda inclui provider/model/account; não é uma separação completa agente/conexão para reproduzir diretamente.
- `src/backend/agent/skill-tools.ts`: instalação, revisão e habilitação por agente.
- `src/backend/agent/delta-buffer.ts` e `turn-lifecycle.ts`: agrupamento de fragmentos e interrupção por turno.

### OpenCode

Snapshot: `488a781b434df630e8eaf6674c037289d8849bc8`, branch `dev`, origem `https://github.com/anomalyco/opencode.git`.

- [Schema de agente](https://github.com/anomalyco/opencode/blob/488a781b434df630e8eaf6674c037289d8849bc8/packages/schema/src/agent.ts): modos, instruções, modelo opcional e permissões.
- `packages/core/src/skill.ts` e `skill/discovery.ts`: registro e descoberta de skills com filtro por política.
- `packages/core/src/provider.ts` e `integration/connection.ts`: provedores e identidade de conexão.
- `packages/schema/src/session.ts`: `parentID` e resultado da sessão.
- `packages/core/src/session/execution.ts`, `stop-tree.ts` e `runner/live-text.ts`: execução, cancelamento de descendentes e texto em andamento.

### Tauri

O transporte segue os [canais para streaming](https://v2.tauri.app/develop/calling-frontend/#channels) e os [comandos assíncronos](https://v2.tauri.app/develop/calling-rust/#async-commands) documentados pelo Tauri. A fronteira é Rust ↔ WebKitGTK, sem runtime Electron.

## Validação e instalação

Comandos no README. O smoke usa banco e arquivos temporários, sem acessar a experiência pessoal. Os atalhos do usuário apontam para uma cópia independente do build embutido; install-desktop.py atualiza binário, launcher e ícone sem alterar outros favoritos.
