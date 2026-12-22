# Internet, provedores e equipe do Atlas

## Projetos consultados

Contagem aproximada do GitHub em 21 de dezembro de 2026. Os padrões abaixo servem como referência de arquitetura.

| Projeto | Estrelas | Aplicação ao Orquestra |
| --- | ---: | --- |
| [OpenCode](https://github.com/anomalyco/opencode) | 235 mil | Separar catálogo, credenciais e adaptadores por provedor. Licença MIT. |
| [LibreChat](https://github.com/LibreChat-AI/LibreChat) | 48 mil | Integrar OpenAI e Claude com uma configuração de agente própria e controlar ferramentas separadamente. Licença MIT. |
| [OpenBot, referência local](https://github.com/openbot-hub/openbot/tree/9cb54399b7aa1e538d966baaaca9f5242ca95a17) | Não conferidas nesta revisão | PolyForm Noncommercial 1.0.0. Comportamento consultado para a identidade, delegação e configuração das skills. Implementação independente. |
| [Open WebUI](https://github.com/open-webui/open-webui) | 162 mil | Manter provedores de pesquisa substituíveis. A licença atual exige análise antes de reutilizar código ou marca. |
| [SearXNG](https://github.com/searxng/searxng) | 41 mil | Hospedar um metabuscador com [API JSON](https://docs.searxng.org/dev/search_api.html), sem credencial paga de busca. Licença AGPL-3.0. |
| [OpenCut](https://github.com/OpenCut-app/OpenCut) | 101 mil | É editor de vídeo. A referência para provedores e agentes aqui é o OpenCode. |

## Pesquisa pública

No Linux usado para o desenvolvimento, DuckDuckGo HTML e Lite retornaram HTTP 202 com verificação humana. Bing RSS e MediaWiki JSON responderam ao teste. A busca usa Bing RSS como integração de melhor esforço e Wikipédia em português como reserva. O feed RSS não oferece um contrato oficial de API para esta integração. SearXNG hospedado pelo próprio usuário é uma opção para substituir essa dependência em uma próxima versão.

No chat, o Atlas mostra a consulta e pede autorização antes de enviá-la. Pedidos iniciados por “Pesquise” e pedidos “Descreva … sem spoilers” acionam esse fluxo sem depender de uma decisão do modelo. O modelo recebe títulos, trechos e links depois da aprovação. Os resultados ficam disponíveis em **Ver resultado**. O conteúdo externo não pode disparar outras ferramentas no mesmo turno.

Perguntas como “Quando estreia Vingadores Doomsday?” iniciam a proposta de busca sem um comando especial. O Atlas também verifica algumas respostas locais de falta de acesso antes de mostrá-las. A consulta precisa de confirmação e não é iniciada em turnos com anexos. A busca compara números e meses da resposta com os trechos retornados. Essa checagem não garante a veracidade das conclusões.

## Ditado local

O modelo multilíngue faster-whisper-small em ~/.local/share/orquestra-ade/speech-fast começa a carregar ao abrir o microfone. Na ausência dele o aplicativo usa speech-model. A transcrição prioriza português, usa CPU int8 e preenche uma mensagem editável. A onda é calculada a partir da amplitude do áudio local. O botão de descarte cancela a gravação e a confirmação inicia a transcrição. O limite é de 60 segundos.

## APIs oficiais

Ao criar um agente, selecione **OpenAI API** ou **Claude API**, informe um modelo da sua conta e forneça a variável de ambiente `ORQUESTRA_OPENAI_API_KEY` ou `ORQUESTRA_ANTHROPIC_API_KEY` ao processo do aplicativo. Por exemplo, abra o binário instalado a partir de um terminal que já tenha a variável configurada. O app nunca grava a chave. A assinatura do [ChatGPT](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform) ou do [Claude](https://support.claude.com/en/articles/9876003-why-is-claude-api-usage-billed-separately-from-my-paid-claude-plan) usa cobrança separada das APIs.

Cada envio remoto inclui o texto daquele turno e as instruções do perfil selecionado. Anexos, histórico, memórias e ferramentas locais ficam no Orquestra. As respostas são registradas na conversa local. O seletor no cabeçalho do Atlas e dos agentes salva a escolha no perfil e mantém o histórico local. O Atlas começa com Qwen local. Ao selecionar ChatGPT via Codex ou Claude API, a próxima mensagem comum usa essa conexão. Os comandos diretos do computador e as buscas reconhecidas pelo Atlas continuam sob controle local. A delegação exige um pedido explícito. O catálogo Claude é carregado de /v1/models da Anthropic quando o app recebe ORQUESTRA_ANTHROPIC_API_KEY. O Claude Desktop por si só não habilita o Opus no Orquestra.

## Equipe e MCP

O Atlas pode consultar os últimos turnos salvos da equipe, criar um perfil local após aprovação e delegar uma tarefa a outro agente. O perfil tem um ID persistente. Mudar de modelo ou integração no seletor da conversa preserva as mensagens locais. A troca não envia o histórico ao próximo provedor.

Em **Agentes → Editar perfil → Skills locais**, selecione Revisão, Resumo ou Testes de código e, se quiser, escreva uma rotina personalizada. Os identificadores versionados resolvem modelos de texto internos. Vínculos antigos desconhecidos permanecem inativos e podem ser removidos. Nenhum arquivo, programa ou extensão é carregado por nome. O método `AgentProfile::instruction_document` produz as instruções do perfil e das skills para os adaptadores e as etapas locais de Fluxos. Evite dados confidenciais nessa configuração.

No Atlas, experimente “Peça à Lina que revise o resumo”, “Pode pedir pra Lina revisar este título?” ou “Fale com o Nico: resuma a frase”. O roteador local reconhece formas explícitas em português, inclusive com Nemotron selecionado. Use nome único de um agente ativo. A prévia identifica a tarefa, o destinatário, a integração e o modelo. Confirme para executar. O pedido não passa pela NVIDIA. A delegação aceita modelo local, Codex com ChatGPT ou Claude Code com assinatura verificada. Não há troca automática para API paga. No Claude Code, confirme apenas se o uso extra pago estiver desativado.

A aprovação vale para uma execução e expira após dois minutos. Se o perfil, o modelo ou a integração mudar antes da execução, faça novo pedido. A tarefa e as instruções textuais seguem sem memória, histórico, anexos ou ferramentas. A filtragem de padrões comuns de credenciais é limitada. Verifique o que escreveu antes de autorizar. O resultado aparece no Atlas e na conversa do destinatário como **Pedido do Atlas**, seguido da resposta. Um cancelamento antes da entrega descarta respostas tardias, mas não recupera texto já enviado. Uma resposta do agente não pode aprovar novas ações.

A revisão comportamental do OpenBot usou `src/backend/agent-service.ts` (startTask), `src/backend/agent/skill-tools.ts` (runLocalSkillTool) e os pontos 12 a 15 de [paridade-atlas.md](paridade-atlas.md). O teste `scripts/smoke-desktop.py --team-fixture` utiliza dados e provedores sintéticos isolados e o executável do atalho. O status de login real do Codex é uma verificação separada, sem inferência.

O servidor MCP em `scripts/mcp-agents.py` tem uma ferramenta de criação de rascunhos de agentes locais. Ele funciona por stdio e usa o mesmo código de perfis que o aplicativo. O cliente MCP pode criar um rascunho com nome, especialidade e instruções. O agente só pode conversar ou receber delegações depois de **Salvar e ativar** no aplicativo. O servidor não executa o agente, não altera perfis existentes e não lê arquivos, chaves ou conversas. Use um cliente de confiança com a aprovação de ferramentas ativa.

```bash
python3 -m venv work/mcp-venv
work/mcp-venv/bin/pip install 'mcp>=1.20,<2'
```

No [Claude Code](https://code.claude.com/docs/en/mcp), a partir do checkout:

```bash
claude mcp add --transport stdio orquestra -- \
  "$PWD/work/mcp-venv/bin/python" "$PWD/scripts/mcp-agents.py" \
  --binary "$HOME/.local/share/orquestra-ade/bin/orquestra-ade"
```

No Codex CLI, use a mesma linha de execução após `codex mcp add orquestra --`. Volte o foco à janela do Orquestra para atualizar a lista. Para testes, defina `ORQUESTRA_DATA_DIR` no processo do servidor MCP apontando para uma pasta isolada.

O ChatGPT web e os conectores remotos do Claude exigem um transporte diferente. Para o [ChatGPT](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt), verifique o plano e a permissão do workspace para escrita via MCP. O ChatGPT tem um túnel seguro em superfícies elegíveis. O [Claude web](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) conecta a partir da nuvem da Anthropic. Esta versão deixa a porta fechada e não publica um servidor remoto.

## ChatGPT via Codex e ações locais

O [Codex CLI](https://developers.openai.com/codex/noninteractive/) precisa estar autenticado com ChatGPT. O adaptador verifica o tipo de login antes de cada envio, usa o modelo padrão do CLI quando o campo contém `auto` e não muda para uma chave de API se o login falhar. O turno usa uma pasta temporária, sessão efêmera e sandbox de leitura, com shell, apps, pesquisa e subagentes desabilitados. Os limites da conta se aplicam. A conversa fica no Orquestra. Cada solicitação envia somente o pedido e as instruções do perfil ao Codex.

O [Cua](https://github.com/trycua/cua) (MIT, aproximadamente 37 mil estrelas na consulta) foi uma referência para separar o controle do computador do modelo. A implementação local usa aplicativos registrados no Linux e libwnck no X11. Não requer o Cua. Ações reconhecidas diretamente no Atlas incluem os seguintes pedidos.

- “Liste os aplicativos” e “Abra a calculadora”. A abertura exige confirmação.
- “Liste as janelas” e “Minimize a janela 123”. Use o número retornado pelo Linux. Também há suporte a “Maximize”, “Restaure” e “Foque”.
- “Liste os agentes” mostra os últimos turnos salvos.
- “Peça ao Programador: escreva uma função Java de soma”. Quando o destino usa Codex, confira a tarefa e autorize o envio.
- “Salve a resposta do Programador como Soma.java”. Revise a prévia antes de confirmar. O Orquestra cria um arquivo em Documentos/Orquestra ADE, sem substituir arquivos ou executar o conteúdo. Peça um único bloco de código ou use a extensão .md para guardar a resposta inteira.

O teste opcional `--with-codex` usa a conta ChatGPT para duas solicitações sintéticas e abre a Calculadora da sessão X11. Use um banco temporário, como faz o script de teste.

## Claude Code pelo login do CLI

Em **Configurações → Conexões e credenciais → Claude Code · assinatura**, escolha **Verificar**. O app procura o executável oficial em `~/.local/bin/claude` e no PATH da sessão. Se faltar, consulte a [instalação oficial](https://code.claude.com/docs/en/setup). Use `claude auth login` e escolha a conta da assinatura. Depois verifique novamente e selecione Claude Code no perfil do agente ou no cabeçalho da conversa. Sonnet, Opus e Haiku são aliases. O acesso a cada modelo depende da conta.

O Orquestra usa [claude auth status e claude -p](https://code.claude.com/docs/en/cli-reference). Revalida o login antes de cada geração, exige método claude.ai e tipo de plano reconhecido, recusa fontes de API e não tenta uma segunda conexão. A [assinatura e o uso programático](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) estão sujeitos aos limites da conta. O status do CLI não garante que o uso extra pago esteja desativado. Confira isso no Claude antes de autorizar cada envio. A opção Anthropic API tem configuração e cobrança próprias.

Somente a mensagem atual e as instruções do perfil seguem por stdin. O processo trabalha numa pasta temporária vazia, com permissões padrão, modo seguro, sem ferramentas, comandos, MCP configurado pelo usuário ou persistência de sessão. O [modo não interativo](https://code.claude.com/docs/en/headless) exige cuidado com hooks de projetos. O modo bare não usa o login da assinatura. O limite de verificação é 10 segundos e 16 KiB. A geração tem 90 segundos, uma rodada, 256 KiB para a resposta JSON e 64 mil bytes de texto. Cancelar descarta o processo. Não se leem arquivos de credenciais do CLI.

Validação local com CLI simulado em diretório pessoal temporário, registrada em `work/cli-test.log`. A instalação real do CLI, login e geração pela assinatura continuam pendentes.
