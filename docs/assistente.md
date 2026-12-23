# Atlas, agentes e equipe

## Atlas

- **Comandos diretos**, sem modelo: hora, clima, lembretes, volume, brilho, mídia, bloqueio de tela, estado do computador, memória, busca de arquivos, sites, resumo do dia e leitura da tela.
- **Modo assistente** (Configurações, desligado de fábrica): com o Claude ou o Nemotron, o Atlas encadeia ferramentas (`agent_loop.rs`). A conversa recente e os resultados vão para o provedor escolhido. Ver [Claude pela assinatura](integracoes-atlas.md#claude-pela-assinatura).
- **Controle de janelas** (`pilot.rs`, `pilot.py`): lê botões e campos pela acessibilidade do Linux. Quando um programa não os mostra, como Discord, navegadores e jogos, usa a imagem da janela e move o mouse até o ponto. Uma autorização por aplicativo em cada tarefa. Enviar, apagar, comprar, Enter e similares sempre perguntam. Campos de senha são recusados.
- **Outras ações**: fechar aplicativo, mover arquivo, rolar e trocar de aba, notícias (Google Notícias), câmera, suspender, reiniciar ou desligar, abertura automática, limpar miniaturas, tempo de uso dos aplicativos (desligado de fábrica) e preparar e-mail ou compromisso no programa padrão, sem enviar.

## Chamada

**Iniciar chamada** liga a escuta e o modo assistente (`voice.rs`, `listen.py`, `useCall.ts`). A partir daí, qualquer fala é um pedido.

- A fala é transcrita no computador. O texto, o conteúdo das janelas e a conversa recente vão para a Anthropic ou a NVIDIA.
- Ver e usar janelas, buscar arquivos e consultar memórias não pedem confirmação durante a chamada. Enviar, apagar, comprar, fechar, desligar e usar a câmera pedem. Só uma frase que seja inteira um “sim” confirma.
- “Pare” ou Esc duas vezes interrompe a fala e a tarefa. `escape.py` observa somente a tecla Esc, e só durante a chamada.
- **Mudo** encerra o processo do microfone. “Encerrar a chamada” fecha tudo.
- Com outro programa na frente, uma janela pequena mostra o estado e os botões.
- Nas Configurações, dá para exigir a palavra “Atlas” em cada pedido.
- **Voz natural** (`speak.py`): Piper `faber`, com fonemas do `espeak-ng` do sistema. Sem o modelo, usa o `spd-say`.
- **Voz do dono** (`voiceprint.py`, `learn.py`): três frases geram uma assinatura guardada só no computador, em `voice/owner.json`. Trechos com menos de 0,8 s de fala, como “sim”, não são comparados. É um filtro de conforto, não uma trava de segurança.

```bash
python3 scripts/install-voices.py
```

Fora da chamada, pedem confirmação: tela, arquivos, texto copiado, memórias e qualquer ação depois de conteúdo vindo da internet. Texto com possível credencial não volta ao modelo.

## Agentes

- Cada agente tem um `AGENTS.md`, editável no perfil, importável de um `CLAUDE.md` e copiado em `agents/<id>/AGENTS.md` na pasta de dados.
- **Skills**: importe um `SKILL.md` ou procure os do Claude Code e do Codex no computador. São texto. Não executam nada nem dão permissões.
- **Subagentes** (`team.rs`): um líder divide o pedido em até seis tarefas por etapas, roda cada etapa em paralelo, repassa as entregas à próxima e consolida. Podem ser salvos ou temporários, com um só nível. O painel Equipe mostra tarefa, estado e entrega.
- **Delegação**: “Peça à Lina: …” ou `@Lina …` na conversa do Atlas.
- **Conversa em grupo**: `@Lina @Nico qual título é melhor?`. Cada um responde na ordem, lendo os anteriores. Até seis agentes.
- **Claude com pasta de trabalho**: lê, altera e roda comandos só naquela pasta, isolado e sem internet.
- **Codex com pasta de trabalho**: lê, altera e executa somente no isolamento `workspace-write` daquela pasta.
- **Rotinas**: rodam no horário com o aplicativo aberto. Atraso maior que uma hora espera a próxima vez.
- **Fluxos**: ver [fluxos.md](fluxos.md).

## Origem

`assistant.rs`, `agent_loop.rs`, `pilot.*` e `voice.rs` adaptam para Rust e Linux comportamentos do OpenUltron, revisão `655b514d`, Apache-2.0 (`assistant_tools.py`, `pc_control.py`, `pilot_mode.py`, `ultron_brain.py`, `ultron_desktop.py`, `voice_id.py`). Licença e NOTICE em [licenses](licenses/). A voz do dono usa o WeSpeaker ResNet34 treinado no VoxCeleb (CC BY 4.0) e a voz natural usa o Piper `faber` (dados CC0). Os modelos não ficam no repositório. Agentes e equipes seguem o comportamento do OpenBot com implementação própria, sem código ou arte dele.

## Teste

```bash
python3 scripts/smoke-assistente.py --call
```

Exige `TAURI_DRIVER` e `WEBKIT_WEBDRIVER`. Usa banco temporário e provedor simulado. `--call` faz uma chamada com fala sintética e `--call --live` usa a assinatura Claude real. `--call --owner` testa a voz do dono e a voz natural. `--calculator` opera a Calculadora. Sem opções, cobre equipe, grupo, skills, rotinas, rolagem e telas. Com `--claude`, usa o CLI instalado contra uma API simulada e testa ferramentas, isolamento da pasta e fluxo em paralelo.
