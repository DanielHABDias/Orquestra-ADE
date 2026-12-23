# Atlas, agentes e equipe

## Atlas

- **Comandos diretos**, sem modelo: hora, clima, lembretes, volume, brilho, mídia, bloqueio de tela, estado do computador, memória, busca de arquivos, sites, resumo do dia e leitura da tela.
- **Modo assistente** (Ajustes, desligado de fábrica): com o Claude ou o Nemotron, o Atlas encadeia ferramentas (`agent_loop.rs`). A conversa recente e os resultados vão para o provedor escolhido. Ver [Claude pela assinatura](integracoes-atlas.md#claude-pela-assinatura).
- **Controle de janelas** (`pilot.rs`, `pilot.py`): lê botões e campos pela acessibilidade do Linux. Quando um programa não os mostra, como Discord, navegadores e jogos, usa a imagem da janela e move o mouse até o ponto. Uma autorização por aplicativo em cada tarefa. Enviar, apagar, comprar, Enter e similares sempre perguntam. Campos de senha são recusados.
- **Mouse é da pessoa**: o Atlas só age com o mouse parado. Se você o mexer no meio, a tarefa para. Um anel mostra onde ele clica.
- **Abas**: “vai para a aba do YouTube” acha a aba já aberta. Quando o navegador não informa as abas, percorre uma a uma lendo o título da janela.
- **Outras ações**: fechar aplicativo, mover arquivo, rolar e trocar de aba, notícias (Google Notícias), câmera, suspender, reiniciar ou desligar, abertura automática, limpar miniaturas, tempo de uso dos aplicativos (desligado de fábrica) e preparar e-mail ou compromisso no programa padrão, sem enviar.

- **Agendar por conversa**: “na sexta às 15h me pergunte se enviei o contrato” cria uma rotina de uma vez só. Também aceita diária e semanal.
- **Fila**: dá para enviar enquanto ele trabalha. Os pedidos ficam visíveis, editáveis e guardados. Parar ou falhar pausa a fila.
- **Ctrl+Alt+A** traz o Atlas de qualquer programa (`summon.rs`, X11). Avisos do sistema aparecem quando a janela não está em foco. Os dois se desligam nos Ajustes.
- **Busca e exportação**: a busca procura nas mensagens de todas as conversas, e o menu do agente exporta em Markdown para `Documentos/Orquestra ADE`.
- **Anexos**: até 40 mil caracteres para Claude e NVIDIA, 5 mil no modelo local. O que passar disso é avisado. A pergunta seguinte ainda encontra o último anexo. No modo assistente, o modelo vê a própria foto (`look_attachment`), reduzida a 1568 px. Como um arquivo pode vir de qualquer pessoa, ações depois dele pedem confirmação.
- **Colar e arrastar**: imagens copiadas e arquivos soltos na conversa viram anexo. Texto colado maior que o campo também.
- **Busca rápida** (Ctrl+K, `Palette.vue`): abre agentes, telas e ações, encontra mensagens e manda um pedido ao Atlas. Ctrl+vírgula abre os Ajustes.
- **Mensagens**: copiar, editar e enviar de novo, tentar de novo após falha, copiar código e horário na conversa. Mensagens anteriores a esta versão não têm horário.
- **Desempenho**: a abertura lê do disco só as 120 últimas mensagens de cada agente, e o resto quando alguém sobe ou busca. O texto que chega é desenhado a cada 40 ms. `scripts/smoke-assistente.py --bench` mede abertura, memória e uma resposta longa. `--app` compara duas versões.
- **Conversa longa**: o modelo recebe o fim da conversa e procura o resto com `search_conversation`, que segue a mesma regra de privacidade do histórico. A tela desenha as últimas 60 mensagens e carrega as anteriores ao subir.
- **Pedido em andamento**: se o aplicativo fechar no meio, o pedido volta na fila pausada. Pedidos com anexo não voltam.
- **Segredos** (`guard.rs`): chaves, senhas escritas como “senha: x”, códigos de verificação e cartões viram `[oculto]` no histórico e nos resultados enviados ao modelo. Não cobre imagens da tela nem formatos desconhecidos.

## Chamada

**Iniciar chamada** liga a escuta e o modo assistente (`voice.rs`, `listen.py`, `useCall.ts`). A partir daí, qualquer fala é um pedido.

- A fala é transcrita no computador. O texto, o conteúdo das janelas e a conversa recente vão para a Anthropic ou a NVIDIA.
- Ver e usar janelas, buscar arquivos e consultar memórias não pedem confirmação durante a chamada. Enviar, apagar, comprar, fechar, desligar e usar a câmera pedem. Só uma frase que seja inteira um “sim” confirma.
- “Pare” ou Esc duas vezes interrompe a fala e a tarefa. `escape.py` observa somente a tecla Esc, e só durante a chamada.
- **Mudo** encerra o processo do microfone. “Encerrar a chamada” fecha tudo.
- Com outro programa na frente, uma janela pequena mostra o estado e os botões.
- Nos Ajustes, dá para exigir a palavra “Atlas” em cada pedido.
- **Voz natural** (`speak.py`): Piper `faber`, com fonemas do `espeak-ng` do sistema. Sem o modelo, usa o `spd-say`.
- **Voz do dono** (`voiceprint.py`, `learn.py`): três frases geram uma assinatura guardada só no computador, em `voice/owner.json`. Trechos com menos de 0,8 s de fala, como “sim”, não são comparados. É um filtro de conforto, não uma trava de segurança.

```bash
python3 scripts/install-voices.py
```

Fora da chamada, pedem confirmação: tela, arquivos, texto copiado, memórias e qualquer ação depois de conteúdo vindo da internet. Texto com possível credencial não volta ao modelo.

## Agentes

- Cada agente tem um `AGENTS.md`, editável no perfil, importável de um `CLAUDE.md` e copiado em `agents/<id>/AGENTS.md` na pasta de dados.
- **Ajustar por descrição**: no perfil, escreva o que mudar. Os campos são preenchidos e só valem depois de salvar.
- **Skills**: importe um `SKILL.md` ou procure os do Claude Code e do Codex no computador. São texto. Não executam nada nem dão permissões.
- **Subagentes** (`team.rs`): um líder divide o pedido em até seis tarefas por etapas, roda cada etapa em paralelo, repassa as entregas à próxima e consolida. Podem ser salvos ou temporários, com um só nível. O painel Equipe mostra tarefa, estado e entrega.
- **Delegação**: “Peça à Lina: …” ou `@Lina …` na conversa do Atlas.
- **Conversa em grupo**: `@Lina @Nico qual título é melhor?`. Cada um responde na ordem, lendo os anteriores. Até seis agentes.
- **Claude com pasta de trabalho**: lê, altera e roda comandos só naquela pasta, isolado e sem internet.
- **Codex com pasta de trabalho**: lê, altera e executa somente no isolamento `workspace-write` daquela pasta.
- **Rotinas**: rodam no horário com o aplicativo aberto. Atraso maior que uma hora espera a próxima vez. A de uma vez só ainda roda com até sete dias de atraso e depois se desliga.
- **Fluxos**: ver [fluxos.md](fluxos.md).

## Origem

`assistant.rs`, `agent_loop.rs`, `pilot.*`, `guard.rs` e `voice.rs` adaptam para Rust e Linux comportamentos do OpenUltron, revisão `655b514d`, Apache-2.0 (`assistant_tools.py`, `pc_control.py`, `pilot_mode.py`, `ultron_brain.py`, `ultron_desktop.py`, `voice_id.py`, `ultron_safety.py`, `desktop_control.py`). Licença e NOTICE em [licenses](licenses/). A voz do dono usa o WeSpeaker ResNet34 treinado no VoxCeleb (CC BY 4.0) e a voz natural usa o Piper `faber` (dados CC0). Os modelos não ficam no repositório. Agentes e equipes seguem o comportamento do OpenBot com implementação própria, sem código ou arte dele.

## Teste

```bash
python3 scripts/smoke-assistente.py --call
```

Exige `TAURI_DRIVER` e `WEBKIT_WEBDRIVER`. Usa banco temporário e provedor simulado. `--call` faz uma chamada com fala sintética e `--call --live` usa a assinatura Claude real. `--call --owner` testa a voz do dono e a voz natural. `--work` cobre fila, agendamento, busca, exportação, ajuste de perfil e atalho. `--files` cobre anexos, foto, colar, soltar, copiar, Ctrl+K, mensagens antigas, conversa longa e fechamento no meio, e com `--live` usa o Claude real. `--calculator` opera a Calculadora. Sem opções, cobre equipe, grupo, skills, rotinas, rolagem e telas. Com `--claude`, usa o CLI instalado contra uma API simulada e testa ferramentas, isolamento da pasta e fluxo em paralelo. `scripts/smoke-controle.py --tabs` testa mouse, anel e abas direto no `pilot.py`, somente em tela virtual.
