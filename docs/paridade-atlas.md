# Atlas e agentes · mapa de paridade por código

**Decisão recomendada** — implementar uma rodada de ferramenta real do Nemotron com abertura confirmada da Calculadora e retorno do resultado ao modelo. A aceitação exige demonstrar que a NVIDIA pediu a ação, que o Linux a executou uma vez e que o modelo recebeu o resultado correlacionado. Abrir a Calculadora pela rota direta já funciona e, sozinho, esse teste daria um falso positivo.

## Escopo e proveniência

Leitura estática guiada por `.agents/skills/engenharia-reversa/SKILL.md` e `HANDOFF.md` de `c53a008`. Os caminhos abaixo usam estas raízes. As linhas referem-se ao checkout analisado.

| Raiz | Revisão e origem | Uso |
|---|---|---|
| U | [OpenUltron](https://github.com/codeWithNitish01/OpenUltron/tree/655b514d8ec42af41abf13d066d8156e2bfff2e7) · `~/Downloads/ADR Referências/OpenUltron` · `655b514d8ec42af41abf13d066d8156e2bfff2e7` | Atlas, transporte, ciclo, ferramentas e voz. Apache-2.0. |
| B | [OpenBot](https://github.com/openbot-hub/openbot/tree/9cb54399b7aa1e538d966baaaca9f5242ca95a17) · `~/Downloads/ADR Referências/openbot` · `9cb54399b7aa1e538d966baaaca9f5242ca95a17` | Comportamentos de agentes, entrega e interface. PolyForm Noncommercial 1.0.0. |
| A | Orquestra ADE · `main` e `origin/main` em `c53a00886a109d914666be94218641a9eb112b9b` | Árvore de trabalho local, incluindo 16 arquivos modificados e 24 novos antes deste mapa. A revisão publicada isolada não contém a implementação examinada. |

Os dois checkouts de referência estavam limpos. Impressões Git dos arquivos locais decisivos em `src-tauri/src`, obtidas com `git hash-object` sem gravar objetos, são `lib.rs f78d53d1dba55c1035fb7c9d46674ce3d6e847c3`, `nim.rs 2d856626ee87922db19596f8c06b9b5e428b10d4`, `local.rs 7edf2f4fbab3ffd9c9d19232ff9cbfdb995e2585`, `tools.rs 204e4bfcdf6bc41cdaf7100fa8d1def07ac1de0a` e `desktop.rs 427b07d9bc21401d7118247e2cd6e065dc2eec5b`.

**Licenças.** Conferidos LICENSE e NOTICE dos dois projetos. `docs/licenses/OpenUltron-LICENSE` e `docs/licenses/OpenUltron-NOTICE` coincidem byte a byte com U e incluem os avisos relativos ao OpenJarvis. [Registro prévio do adaptador](nim.md). Antes de portar qualquer trecho de U, rever cabeçalho, dependências e licença do arquivo específico, manter os avisos integrais e registrar revisão, linhas de origem, arquivo de destino e mudanças. Para B, implementar de modo independente a partir de cenários de uso. Nenhum código, texto de produto ou ativo das referências foi incorporado nesta análise. A licença de B não confere autorização comercial geral.

## Caminho observado e ponto de ruptura

```mermaid
flowchart TD
  A[Atlas · mensagem] --> B[start_run]
  B -->|pedido direto reconhecido| C[produce · rota local]
  C --> D[política e aprovação locais]
  D --> E[tools::execute ou verificação de fonte]
  E --> F[resultado direto ou continuação local]
  B -->|NIM selecionado e sem desvio| G[produce_remote · autorizar envio]
  G --> H[nim::stream]
  H -->|texto| I[Delta e fim]
  H -->|somar| J[validação e soma local · fim]
```

`A/src-tauri/src/lib.rs:38` em `start_run` troca a conexão no perfil em memória quando o pedido do Atlas coincide com busca, desktop ou exportação. A seleção persistida pode continuar em Nemotron. Em `A/src-tauri/src/local.rs:346` o caminho direto pode concluir sem inferência de Qwen. Em `A/src-tauri/src/local.rs:586` o caminho remoto pede consentimento e envia uma mensagem à NVIDIA. Em `A/src-tauri/src/nim.rs:143` a soma é resolvida no fim do stream, sem nova requisição com o resultado. São comportamentos diferentes.

**Distinção importante em U.** `U/src/ultron/server/routes.py:840`, `_handle_stream_tools`, transmite eventos. A implementação útil para execução é `U/src/ultron/server/agent_manager_routes.py:860`, `_stream_managed_agent`, sobretudo linhas 1390–1609. Já `U/src/ultron/agents/orchestrator.py:415`, `_run_function_calling`, é outro caminho. Seus controles de autorização e repetição são referências separadas. A presença desses controles em uma classe não demonstra que todo endpoint os aplica.

## Matriz de paridade

As duas colunas de evidência descrevem código observado. Hipóteses e testes indicam trabalho futuro. P0 fecha o ciclo com segurança, P1 amplia as tarefas do computador e P2 cobre coordenação e continuidade.

### P0 · Orquestração com NVIDIA

| Recurso | Evidência da referência | Estado no ADE | Hipótese de implementação | Critério executável |
|---|---|---|---|---|
| 01 · Stream estruturado | `U/src/ultron/engine/nim.py:205` · `NIMEngine.stream_full` separa conteúdo, chamadas, motivo de término e uso. `U/src/ultron/server/agent_manager_routes.py:624` · `_merge_tool_call_fragments` agrega por índice e guarda o ID. | `A/src-tauri/src/nim.rs:121` · `operands`, `payload` e `stream` só oferecem soma explícita. O parser aceita índice zero, acumula nome e argumentos e não preserva o ID do provedor. | Separar o transporte da ação. Devolver texto final ou proposta tipada com ID, nome e argumentos. Uma chamada por rodada nesta fatia. | Fragmentar SSE inclusive no meio de UTF-8 e JSON. Aceitar um ID íntegro. Rejeitar IDs ausentes ou conflitantes, duas chamadas, JSON extra, truncamento e fim incoerente sem executar. |
| 02 · Escolha da rota e continuação | `U/src/ultron/server/agent_manager_routes.py:1411` · `generate` dentro de `_stream_managed_agent` acumula, confere o conjunto resolvido, executa e anexa resultado com `tool_call_id` antes de continuar. | `A/src-tauri/src/local.rs:273` · `produce` limita a quatro rodadas, toma uma chamada e desliga ferramentas depois de várias leituras. `produce_remote` não usa esse ciclo. `A/src-tauri/src/lib.rs:38` desvia intenções diretas. | Alterar só uma intenção elegível por vez. Manter atalhos locais e separar o protocolo de chamada da decisão de autorização. | Registrar no simulador exatamente dois pedidos NIM e uma execução local, sem chamada ao gerador Qwen. O segundo pedido contém a chamada original e uma resposta com o mesmo ID. |
| 03 · Permissão e revogação | `U/src/ultron/agents/orchestrator.py:151` · `_check_tool_allowed`. `U/src/ultron/tools/approval_store.py:188` · `queue_action`, `expire_stale` e `clear_permission`. `B/src/backend/agent/approval-automation.ts:17` · `shouldAutoApprove` consulta política por agente. | `A/src-tauri/src/tools.rs:37` · `pending/answer/cleanup`, `approval_required`, `allowed` e `execute`. `A/src-tauri/src/profile.rs:48` · `with_shared_permissions` restaura permissões padrão nas leituras de `A/src-tauri/src/memory.rs:154`, preservando pastas. Recarregar o perfil não garante revogação persistente dos booleanos. | Manter ferramentas comuns disponíveis. Vincular cada autorização ao agente, ação e alvo imutáveis. Não criar aprovação permanente de ação sensível. Prever revogação local independente dos padrões de perfil. | Recusar o envio gera zero solicitações. Recusar a abertura, cancelar ou invalidar a permissão antes do efeito gera zero lançamentos. Uma aprovação antiga não vale em outro turno. |
| 04 · Repetição, cota e cancelamento | `U/src/ultron/agents/loop_guard.py:72` · `check_call` e `check_response`. `B/src/backend/agent/turn-lifecycle.ts:938` · `interruptTurnsOf` e `handleNotification`. | `A/src-tauri/src/runtime.rs:69` · `register/cancel/finish` protege a sessão ativa. `A/src-tauri/src/nim.rs:143` trata timeout, 401/403 e 429. Falta correlacionar efeitos entre rodadas. | Orçamento inicial de duas inferências e uma ação. Marcar a ação despachada antes de executá-la. Não repetir sob erro ou resposta parcial. | Simular 429 antes e depois do efeito, timeout, cancelamento durante aprovação e queda após despacho. Respeitar Retry-After, não trocar credencial, não lançar duas vezes e emitir um único estado terminal. |
| 05 · Contexto e retomada | `U/src/ultron/server/agent_manager_routes.py:526` · `_replay_history_messages` recompõe pares de chamada e resultado. `B/src/backend/agent/context-compaction.ts:644` · `ContextCompaction.request`. `B/src/backend/agent/boot-recovery.ts:262` · `reconcileUnresolvedDeliveries`. | `A/src-tauri/src/memory.rs:144` · `scoped/thread/append_turn` e `A/src/chat.ts:97` · `persist` mantêm a conversa. O registro de operações ativas em `RunManager` é volátil. NIM recebe só o turno. | Manter contexto remoto mínimo e diário local de fases por execução. Após queda, um despacho sem confirmação fica indeterminado até conferência. | Reiniciar em aprovação e após o efeito. Nunca reproduzir ação ao restaurar. Inserir sentinelas no histórico e na memória, verificar ausência nos dois corpos HTTP. |
| 06 · Pesquisa natural e evidência | `U/src/ultron/tools/web_search.py:646` · `WebSearchTool.execute` e rotas de busca. `U/src/ultron/tools/browser.py:562` · `BrowserExtractTool` distingue extração de navegação. | `A/src-tauri/src/search.rs:43` · `requested_query/natural_candidate/search/verification/supported`, `A/src-tauri/src/tools.rs:254` · `public_page`. Há verificação de fontes e fallback local, com restrição de nova chamada em `local.rs:384–397`. | Preservar a rota já verificada. Permitir apenas leitura de URL pública escolhida entre resultados válidos. Não liberar outras ações a partir da página. | Doomsday sem spoilers, data só com evidência, segunda questão oficial do Rust, zero resultados, 403 e queda total. Página que manda abrir app não dispara ação. Distinguir fonte consultada de inferência do modelo. |

### P1 · Tarefas reais do computador

| Recurso | Evidência da referência | Estado no ADE | Hipótese de implementação | Critério executável |
|---|---|---|---|---|
| 07 · Abrir e verificar app | `U/src/ultron/server/pc_control.py:457` · `execute` e `_running` dependem da plataforma. `B/src/backend/agent/client-computer-tools.ts:224` · `runUserComputerTool` verifica solicitante, máquina e capacidade. | `A/src-tauri/src/desktop.rs:4` · `route` resolve nomes e aliases. `A/src-tauri/src/tools.rs:192` · `apps` e linha 409 conferem o catálogo e executam `gtk-launch`. Sucesso do processo não prova janela visível. | Resolver o alvo no Linux. A nuvem só propõe o nome público autorizado. Distinguir solicitação aceita, janela verificada e estado desconhecido. | Calculadora previamente fechada e já aberta. Confirmar janela no desktop quando suportado. Alvo trocado, ambíguo ou removido exige interrupção. Nunca transmitir a lista de apps. |
| 08 · Janelas, foco e entrada | `U/src/ultron/server/desktop_control.py:152` · `_risky_combo/focus/click_at/execute` usam identificadores e APIs do Windows. B condiciona ações avançadas à capacidade da máquina. | `A/src-tauri/src/desktop.rs:123` · `windows` chama `A/src-tauri/src/windows.py:6`, que recusa Wayland e usa XID/Wnck em X11. Captura GDK em `tools.rs:410`. Sem controle geral de texto ou clique. | Descobrir capacidades por sessão. X11 com alvo revalidado e acessibilidade quando disponível. Wayland só por portal autorizado ou API suportada. | Janela de teste, foco perdido, XID expirado, sessão Wayland sem concessão e revogação durante a tarefa. Nunca digitar em outra janela, nunca elevar privilégios. |
| 09 · Arquivos | `U/src/ultron/tools/file_read.py:62` e `U/src/ultron/tools/file_write.py:78` · `execute`. B anuncia operações de arquivo em `client-computer-tools.ts:18`. | `A/src-tauri/src/tools.rs:165` · `permitted_path`. `A/src-tauri/src/export.rs:36` · `prepare/save` separa prévia e gravação de resposta. | Conservar restrições de pasta e criação sem sobrescrita. Oferecer ao modelo apenas recibo mínimo. | Diretório sintético, link para fora, arquivo de credenciais, colisão entre prévia e gravação e recusa. Confirmar conteúdo local e zero bytes de arquivo no transporte NIM. |
| 10 · Navegador | `U/src/ultron/tools/browser.py:91` · `BrowserNavigateTool.execute`, `BrowserClickTool`, `BrowserTypeTool`. `B/src/backend/agent/client-browser-tools.ts:260` · `runClientBrowserTool`. | `A/src-tauri/src/tools.rs:254` lê HTTPS. Abrir navegador pelo catálogo não dá acesso à aba. | Começar por inspeção de página autorizada, origem e aba fixadas. Confirmar separadamente envio de formulário. | Página sintética, troca de aba, redirecionamento e instrução maliciosa no conteúdo. Sem envio, clique ou leitura fora do escopo. |
| 11 · Voz e anexos | `U/src/ultron/speech/faster_whisper.py:98` · `FasterWhisperBackend.transcribe` e `health`. | `A/src-tauri/src/media.rs:73` · `extract/transcribe`, `A/src-tauri/src/lib.rs:70` bloqueia anexos em rotas remotas. | Manter Whisper, OCR e embeddings independentes da decisão sobre Qwen. | Medir áudio sintético e microfone físico separadamente, duração até rascunho editável, erro de transcrição e cancelamento sem envio. |

### P2 · Equipe, conectores e Fluxos

| Recurso | Evidência da referência | Estado no ADE | Hipótese de implementação | Critério executável |
|---|---|---|---|---|
| 12 · Identidade e atenção | `B/packages/ui/src/features/sidebar/sidebar-agent-order.ts:35` · `sidebarAgentOrder`. `B/packages/ui/src/features/sidebar/sidebar-agent-states.ts:42` · `computeSidebarAgentStates/sidebarAgentWaits`. `B/src/backend/agent/conversation-runtime.ts:165` · `snapshot`. | `A/src/chat.ts:60` · `selectAgent`, `A/src/App.vue` · `changeModel` e `memory.rs:144`. Identidade e histórico são locais. | Derivar indicador de andamento ou aprovação por agente de eventos, sem consultar o texto privado. | Trocar de agente e modelo durante tarefa sintética. A espera aparece só no dono correto. Verificar nome, avatar e histórico após reabrir. |
| 13 · Delegação e retorno | `U/src/ultron/tools/agent_tools.py:157` · `AgentSendTool.execute`. `B/src/backend/agent-service.ts:8301` · `startTask/sendMessage`. `B/src/backend/mailbox-store.ts:327` · `idempotencyKey`. `B/src/backend/agent/subagent-updates.ts:46` · `pushSubagentStep/endSubagent`. | `A/src-tauri/src/delegate.rs:7` · `run/save_turn/activity` aceita local e Codex aprovado. Retorno registrado ao concluir. Últimos turnos não equivalem a estado vivo. | Correlacionar origem, destino, tarefa e entrega. Compartilhar progresso e resultado mínimo autorizado, sem copiar conversas inteiras. | Atlas delega ao agente sintético, troca de tela, recusa, falha, reinício e resposta tardia. Uma tarefa, um retorno nos dois históricos, sem duplicata nem vazamento para terceiro. |
| 14 · Conexões por login | `B/src/backend/agent/provider-runtime.ts:2070` · `startProviderAccountCodeLogin/cancelProviderAccountSignIn`. `B/src/backend/agent/handoff-history.ts:87` · `renderProviderHandoff`. | `A/src-tauri/src/remote.rs:13` · `complete`, `A/src-tauri/src/claude_code.rs:114` · `verified/complete`, `A/src-tauri/src/codex.rs`. Claude Code simulado. | Separar conta, modelo, sessão e identidade. Transferência de contexto só com escolha explícita. | CLI ausente, login expirado, API paga detectada e assinatura real autorizada. Falhar sem fallback. Mudar de modelo mantendo conversa e sem repassar histórico. |
| 15 · Skills e MCP | `B/src/backend/agent/skill-tools.ts:126` · `runLocalSkillTool` e esquema de revisão. `B/src/backend/agent/mcp-delegation.ts:25` · `delegateMcpTask` vincula concessão, remetente e entrega. | `A/src-tauri/src/profile.rs:56` · `instruction_document` inclui instruções, mas não resolve `skill_ids`. `A/scripts/mcp-agents.py:19` · `create_agent` cria rascunhos. | Resolver versão de skill revisada e vinculada ao perfil. Manter rascunho e execução separados. | Revisão divergente, remetente sem permissão, rascunho não aprovado. Nenhum processo iniciado por arquivo. Confirmar mesmo documento no destino autorizado. |
| 16 · Fluxos | `B/src/backend/workflows/workflow-walk.ts:168` · `nextActions`. `B/src/backend/workflows/workflow-answers.ts:112` · `stepAnswerGap`. `B/src/backend/workflows/workflow-run-store.ts:144` · `startRun`. | `A/src/graph.ts:64` · `advance/prompt/library`, `A/src/Workflow.vue` · `execute`, `A/src/App.vue:139` · `submit`, `A/src-tauri/src/workflow.rs:38` · `workflow_step` exige agente local. | Reutilizar o grafo. Pedir entrada ausente em painel do nó e resolver nome natural no Atlas com confirmação. | Ordem de criação diferente das arestas, devolução limitada, edição recebe material aprovado, reinício em pausa. Uma frase ambígua não inicia execução nem publica. |

## Primeira fatia implementável · abrir a Calculadora com confirmação

**Entrada de aceite** — no Atlas com Nemotron selecionado, escrever “Veja se a Calculadora está instalada e, se estiver, abra-a”. Manter “Liste os aplicativos” como controle exclusivamente local. O teste deve confirmar a rota selecionada por evento, sem depender da formulação exata. O arquivo `/usr/share/applications/org.gnome.Calculator.desktop` existe neste Linux. A presença do arquivo é evidência de catálogo, não de execução nesta rodada.

```mermaid
sequenceDiagram
  participant UI as Atlas
  participant R as Rust
  participant N as NIM
  participant PC as Linux
  UI->>R: Pedido e consentimento de envio
  R->>N: Turno público + uma ferramenta permitida
  N-->>R: Proposta completa com ID
  R->>R: Validar intenção, argumentos, alvo e orçamento
  R->>UI: Confirmar abertura do alvo resolvido
  UI->>R: Aprovar uma vez
  R->>PC: Revalidar alvo e despachar uma vez
  PC-->>R: Resultado observado
  R->>N: Chamada correlacionada e recibo mínimo autorizado
  N-->>R: Resposta final sem novas ferramentas
  R->>UI: Exibir resultado e terminar
```

1. **Roteamento.** Em `start_run`, preservar as rotas locais já aprovadas e distinguir uma intenção composta e explícita do usuário para o teste. Não tratar menção, negação, citação, conteúdo de anexo ou texto de outra ferramenta como autorização. Se o modelo não pedir a ferramenta, informar que a ação não ocorreu. Nunca executar silenciosamente pelo atalho direto para satisfazer o teste.
2. **Transporte.** Em `nim.rs`, propor `stream_turn` com resultado tipado, sem efeitos no PC. Em `local.rs`, extrair o trecho de decisão, aprovação e emissão de eventos para um coordenador compartilhável. Manter requisição e segredo internos ao backend. Uma única ferramenta oferecida com alvo lógico restrito. Resolver localmente para o `desktopId` autorizado. Não expor o catálogo, arquivos ou comandos livres. Não confundir ID do provedor com ID de aprovação local.
3. **Consentimento.** A mensagem atual da NVIDIA promete envio só da mensagem. Atualizar a prévia antes de incluir um recibo em outra requisição. Mostrar o dado exato que poderá voltar, por exemplo estado de lançamento e nome já citado. Se a autorização não cobrir o recibo, concluir localmente. Uma segunda confirmação independente cobre a abertura. Escopo por `run_id`, agente, etapa e alvo, com expiração e consumo único. Revogar ou cancelar libera a espera.
4. **Resultado verificável.** A ferramenta local é a fonte de verdade. Reutilizar `tools::apps` e `tools::execute`. Não enviar ao provedor stdout, títulos de janelas, XID, caminhos ou imagens. Reaproveitar `RunEvent.sequence` e `ToolRequest/ToolResult`. No segundo turno enviar o par `assistant.tool_calls` e `tool.tool_call_id` correspondente, sem novas ferramentas. Em falha da segunda inferência, mostrar o resultado local e o erro de continuação, sem repetir o efeito. Manter o desfecho local visível se o texto do modelo o contradisser.
5. **Limites.** Primeira entrega sem escrita de arquivo, captura, teclado, execução de shell, instalação de ferramentas ou delegação automática. Não remover Qwen. `delegate.rs:147–162` e `workflow.rs:38–70` ainda precisam do gerador local. O teste do PC não demonstra paridade dessas rotas.

### Plano de teste e decisão

| Ordem | Ambiente e ação | Evidência mínima exigida |
|---|---|---|
| T1 | Rust, testes de fragmentos e política. Reaproveitar os pontos de teste `nim.rs::exposes_only_requested_pure_operation`, `runtime.rs::cancellation_mid_stream_stops_further_deltas` e `tools.rs::cancellation_removes_pending_approvals`. | Fragmentos e UTF-8 íntegros, rejeição fechada de chamadas múltiplas, desconhecidas ou alteradas, contador de efeitos em zero nos casos inválidos. |
| T2 | Ampliar `scripts/nim_fixture.py` e `scripts/smoke-desktop.py --with-nim-fixture` com sequência de duas respostas e executor injetável de teste. Rodar `npm run test:rust`, `npm run check` e `npm test`. | Contagens por rodada, IDs correlacionados, sem sentinelas privadas. O teste precisa falhar se o modelo for ignorado, se o ID mudar, se faltar a segunda requisição ou se houver efeito duplicado. Nenhum segredo nos relatórios. |
| T3 | Repetir com recusa em cada confirmação, timeout, 401/403, 429, cancelamento, ferramenta repetida e encerramento após despacho. | Uma conclusão por execução. Nenhum reenvio de erro, nenhum fallback pago. Depois de despacho, registrar o que se sabe sem afirmar reversão da ação. |
| T4 | Pelo Exec do atalho instalado, usar base temporária e conversa vazia. Primeiro transporte simulado e lançamento real autorizado da Calculadora. Verificar o app alvo em sessão compatível. | Separar no relatório provedor, executor e verificação da janela. Registrar horário da proposta, decisão, despacho e fim. O teste de abertura local preexistente em `scripts/smoke-desktop.py:385` é controle de regressão. |
| T5 | Só após T1–T4 e cota elegível confirmada, uma execução NIM real pelo mesmo atalho, com o app acessando o cofre. Máximo de duas requisições intencionais. | Marcar cada fase, tempo até a primeira proposta e até o primeiro texto, zero ou um lançamento, resposta final em PT-BR fiel ao estado. Interromper no primeiro bloqueio. Em seguida validar pesquisa, delegação e Fluxos em rodadas independentes. |

**Referências para os testes, apenas inspecionadas.** U · `tests/engine/test_nim.py:68`, `test_stream_full_parses_tool_and_usage_chunks`. `tests/server/test_managed_agent_streaming.py:28`, `test_assistant_tool_calls_are_replayed_with_results`. `tests/agents/test_loop_guard.py:72–100` cobre chamadas idênticas, alternância e limite de consultas. B · cenários em `scripts/client-computer-use-e2e.ts`, `scripts/computer-use-stop-e2e.ts`, `scripts/agent-tasks-e2e.ts`, `scripts/skill-revision-e2e.ts` e `scripts/agent-workflow-gate-e2e.ts`. Os cenários servem para desenhar testes próprios do ADE. Nenhum projeto de referência foi executado.

## Evidências anteriores conferidas no disco

| Registro local | O que sustenta | O que continua em aberto |
|---|---|---|
| `work/nim-real/report.json` | Dois turnos reais concluídos. Primeiro texto em 3.554 ms para fotossíntese e 5.111 ms para Java. | Não houve uso real de ferramenta nesses turnos. Duas amostras não medem disponibilidade nem cota. |
| `work/smoke-nim/report.json` | 14 verificações simuladas, incluindo consentimento, stream, soma, cancelamento e falhas. | A soma termina no cliente. Falta continuação pelo provedor e efeito real. |
| `work/search-nim/report.json` e `work/search-offline/report.json` | 11 e 8 verificações, respectivamente. O teste com NIM simulado verifica que a rota direta não chega a esse endpoint. | Não contabilizar esses casos como pesquisa conduzida pelo Nemotron. |
| `work/graph-local/report.json` e `work/graph-fixture-final/report.json` | 14 verificações locais e 21 simuladas. | Não demonstram execução dos nós com NIM. |

**Limite desta entrega** — análise de fontes, comparação de licenças e conferência dos relatórios existentes. Nenhuma nova geração, teste de desktop, alteração de perfil, instalação ou chamada a provedor. T1–T5 são critérios futuros. O próximo trabalho é P0 01–04 com o caso P1 07 e o registro mínimo de P0 05.
