# Protótipo NVIDIA NIM no Atlas

Em 21/12/2026 a listagem pública de https://integrate.api.nvidia.com/v1/models continha `nvidia/nemotron-3.5-super-vl-120b-a12b`. A [referência do modelo](https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b/apireference) documenta chat, streaming e ferramentas. A [prototipagem hospedada](https://docs.api.nvidia.com/nim/docs/run-anywhere) depende da conta e dos termos vigentes. A listagem inicial foi pública. Os testes autenticados abaixo não garantem cota nem elegibilidade futura.

## Uso controlado

Confirme que a conta permite prototipagem e confira a cota no portal da NVIDIA. Use uma única chave autorizada. Em **Configurações → Conexões e credenciais → NVIDIA NIM**, cole a chave no campo mascarado e escolha **Salvar**. Para trocar, cole a nova chave e escolha **Substituir**. Para apagar, escolha **Remover** e confirme. O status informa apenas presença, sem validar a conta ou consumir cota.

O app usa o cofre padrão do Linux (Secret Service via libsecret e Python GI). Se estiver bloqueado ou indisponível, desbloqueie o cofre e clique em **Tentar novamente**. A interface não salva em arquivo ou banco. Instalações antigas que já definiram `NVIDIA_API_KEY` no ambiente ainda podem usar essa configuração quando não há chave no cofre. Remover do cofre não altera o ambiente nem revoga a chave no provedor.

No seletor do Atlas escolha Nemotron. Confirme apenas texto público ou sintético. O pedido ao endpoint fixo HTTPS contém um texto de sistema fixo e a mensagem atual. Anexos são bloqueados. Não são incluídos histórico, instruções pessoais ou memórias. A busca e as demais ações diretas continuam locais. A soma, aplicativos do sistema e documentos autorizados podem seguir os ciclos abaixo. Não existe fallback pago ou rotação de chaves. O app informa Retry-After em segundos no 429 e deixa a nova tentativa a cargo do usuário. Volte ao Qwen antes de fechar para que o perfil não continue selecionando uma conexão sem chave.

## Evidências da primeira etapa

- Build Tauri instalado no caminho original. Área de trabalho e favorito GNOME apontam para o mesmo lançador. Em `work/nim-personal.log`, Atlas e um agente programador foram verificados no perfil pessoal, com modelo local e sem endpoint simulado.
- `scripts/smoke-desktop.py --app work/installed-entry.py --with-nim-fixture --output work/smoke-nim` usou o comando Exec do atalho, o mesmo binário, um banco temporário e um servidor HTTP de loopback. O modo de teste exige build de depuração, ORQUESTRA_DATA_DIR e ORQUESTRA_NIM_TEST_PORT. Ele usa uma credencial sentinela fixa. O servidor de teste não encaminha solicitações.
- `work/smoke-nim/report.json` e `work/smoke-nim/nim-fixture.png` registram 14 verificações e 7 requisições recebidas. Tempo entre confirmação e primeiro texto visível de 8 ms para fotossíntese e 10 ms para Java, com respostas pré-definidas. Essas medidas cobrem apenas o fluxo local. Cancelamento após resposta parcial, recusa prévia, timeout, 429, porta fechada e preservação de histórico passaram.
- O caso “Some 17 e 25” aceitou argumentos fragmentados e devolveu 42. Um segundo pedido com argumentos divergentes foi recusado. O backend só oferece a função pura de soma quando a mensagem corresponde ao formato e exige operandos idênticos. Não há execução de comandos, cliques ou funções indicadas por texto livre.
- `work/nim-unit.log` registra 21 testes Rust e 4 de frontend. Para o aceite hospedado, repetir os dois pedidos de texto e a soma com a conta autorizada, medir o primeiro texto e revisar português e correção do Java antes de qualquer mudança do motor padrão.

## Primeiro ciclo de ferramentas do Atlas

Com Nemotron selecionado, “Some 17 e 25” e “Abra a Calculadora” oferecem uma única função compatível com a mensagem. O primeiro consentimento cobre até duas consultas, com a mensagem e o recibo mínimo. A abertura ainda exige aprovação local individual, que expira em 120 segundos. A soma é pura. O adaptador aceita apenas uma proposta completa com ID, nome e argumentos válidos. Texto livre não autoriza ações.

O backend reserva o identificador da execução em `nim_actions` antes do efeito. Uma reserva interrompida impede nova execução automática. A primeira versão do lançador aceitava apenas a Calculadora do GNOME. A continuação associa o resultado ao ID do provedor, sem ferramentas disponíveis. Devolve somente o número ou o estado de aceitação pelo Linux, sem lista de aplicativos, caminhos ou saída de processos. Em caso de falha na continuação, o chat conserva o recibo local. Cancelar após o despacho não desfaz uma abertura.

### Validação pelo Exec do atalho instalado

- Perfil XDG temporário, Atlas vazio e Nemotron real. “Some 17 e 25” retornou 42 em 5,819 s. “Veja se a Calculadora está instalada e, se estiver, abra-a.” retornou o aceite do Linux em 7,729 s. A contagem independente de janelas da Calculadora passou de 1 para 2. Tempos desde a confirmação de envio, incluindo aprovação local automatizada no segundo teste. Uma amostra por pedido, sem estimativa de desempenho médio. Qwen restaurado no perfil de teste. Registro local em `work/nim-loop-real/report.json`.
- Servidor simulado de `scripts/nim_fixture.py`, opção `--with-nim-fixture` em `scripts/smoke-desktop.py`. Acrescentar `--with-nim-calculator` autoriza uma abertura real no teste. Foram 42 verificações, incluindo fragmentação, recibo correlacionado, recusa, cancelamento, argumentos divergentes, duplicata, proposta sem solicitação, desconexão, 401, 429 e timeout. Registro em `work/nim-loop-mock/report.json`. As falhas foram induzidas apenas no servidor local.

## Aplicativos e documentos do Atlas

Em **Configurações → Pasta do Atlas**, informe o caminho absoluto de uma pasta sua sob a pasta pessoal ou /tmp, sem componentes ocultos, links ou permissão de escrita para outros usuários ou grupo. Clique em **Autorizar pasta**. A concessão persiste no banco local do perfil. Autorizar outra pasta invalida a anterior. **Revogar acesso** cancela a concessão para novas operações, inclusive propostas que ainda aguardem execução. O histórico local permanece. A autorização se aplica a este ciclo Atlas/Nemotron. As ferramentas antigas de Qwen continuam com as próprias regras.

Com o Atlas e Nemotron, experimente “Abra o Caracteres, por favor”, “Liste a pasta autorizada”, “Localize nota”, “Leia nota.txt”, “Crie vazio.txt” e “Renomeie nota.txt para final.txt”. Confirme primeiro o envio do tipo de ação e seu estado, depois confira o alvo local antes de aprovar. O modelo não recebe os nomes ou conteúdos de arquivo nessas operações. Pedidos fora das frases reconhecidas podem seguir como chat comum. Confira a descrição do envio antes de aceitar.

- `tools.rs` resolve o nome ou identificador único do catálogo de sistema em /usr/share/applications e revalida o identificador antes de chamar /usr/bin/gio com caminho fixado. Não executa texto do pedido como shell. Atalhos pessoais ficam fora deste ciclo. O recibo representa aceite pelo Linux. O teste de janela é independente.
- `folder.rs` mantém uma concessão por banco, com identidade de dispositivo, inode e UUID. Revalida dentro de uma transação antes do efeito. Usa descritor da pasta, openat2 sem symlinks, criação exclusiva e renameat2 sem substituição. Não segue links nem entra em subpastas. Aceita documentos próprios de nome simples .txt, .md ou .csv em minúsculas. Cria arquivos vazios. Lê UTF-8 até 8 KiB. A listagem filtra até 60 documentos nas primeiras 1001 entradas. Nomes sensíveis comuns são recusados. Use uma pasta de documentos sem segredos.
- `nim.rs` e `local.rs` aceitam somente objeto vazio para as novas chamadas. Os parâmetros vêm do pedido original, validados no Rust. A continuação recebe um recibo fixo. O chat exibe o resultado local. Essas respostas de documentos são excluídas do histórico usado pelo gerador local.

### Evidências do novo ciclo

Exec do atalho instalado, perfil XDG temporário e NVIDIA real. “Abra o Caracteres, por favor.” abriu uma janela (0 → 1) em 8,826 s até a resposta. A listagem retornou nota.txt em 6,800 s. Renomear para final.txt levou 6,301 s e preservou o conteúdo sintético conferido no disco. Uma amostra de cada, incluindo aprovação automatizada. Qwen restaurado no perfil de teste. Relatório e capturas em `work/folder-real/`. A versão dessa medição ainda exibia o comentário genérico do provedor antes da lista. O ajuste final que mostra apenas o resultado local foi testado com servidor simulado.

## Origens e adaptações

- [OpenUltron, agent_manager_routes.py, revisão 655b514](https://github.com/codeWithNitish01/OpenUltron/blob/655b514d8ec42af41abf13d066d8156e2bfff2e7/src/ultron/server/agent_manager_routes.py#L624-L648), funções `_merge_tool_call_fragments` e [`_stream_managed_agent`](https://github.com/codeWithNitish01/OpenUltron/blob/655b514d8ec42af41abf13d066d8156e2bfff2e7/src/ultron/server/agent_manager_routes.py#L1390-L1609). Adaptação em Rust em `nim.rs` e `local.rs` com uma única chamada, autorização local, reserva persistente e retorno mínimo. [Apache 2.0](licenses/OpenUltron-LICENSE) e [NOTICE](licenses/OpenUltron-NOTICE).

- [OpenUltron, src/ultron/engine/nim.py, revisão 655b514](https://github.com/codeWithNitish01/OpenUltron/blob/655b514d8ec42af41abf13d066d8156e2bfff2e7/src/ultron/engine/nim.py#L205-L264). Adaptados para Rust o envio Bearer, a montagem do corpo com ferramentas opcionais e a leitura SSE de texto e chamadas. Endpoint fixo, sem redirecionamentos, validação estrita e limites locais em src-tauri/src/nim.rs. [Apache 2.0](licenses/OpenUltron-LICENSE) e [NOTICE](licenses/OpenUltron-NOTICE).
- [OpenCode, packages/core/src/tool/plugin/websearch.ts](https://github.com/anomalyco/opencode/blob/9ccd5e8a58f2a8c130f8da4993ef9aba37083675/packages/core/src/tool/plugin/websearch.ts) e [packages/core/src/session/runner/llm.ts](https://github.com/anomalyco/opencode/blob/9ccd5e8a58f2a8c130f8da4993ef9aba37083675/packages/core/src/session/runner/llm.ts). Adaptados o tratamento separado de autenticação e limite, e a interrupção da tentativa em curso. Nenhuma repetição automática. [MIT](licenses/OpenCode-LICENSE).
- Implementação com as dependências existentes reqwest, Tokio, futures-util e serde_json. Nenhum pacote Python ou TypeScript dos projetos de origem foi incorporado.

## Revelação temporária

Em **Configurações → Conexões e credenciais → NVIDIA NIM**, o olho ao lado da máscara mostra a chave salva no cofre por até dez segundos. Clique de novo, pressione Esc, mude o foco ou saia da tela para apagá-la da interface. A leitura é exclusiva da janela principal local em foco. O botão não lê a variável de ambiente. O conteúdo só aparece no elemento temporário da tela, sem armazenamento no estado reativo ou no histórico. Evite compartilhar a tela durante a exibição.

Validação com cofre GNOME isolado e dados sintéticos, inclusive após reabrir o aplicativo, registrada em `work/eye-test.log`.
