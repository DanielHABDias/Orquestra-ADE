# Handoff: tornar o Atlas um assistente de verdade

## Prioridade agora

O Atlas é a função principal do Orquestra ADE. As duas prioridades do produto são fazer o Atlas responder e agir melhor e simplificar a interface em torno dele e dos agentes. Voz, novos avatares e opções secundárias ficam para depois. A experiência desejada é a de um assistente local: o usuário diz o que quer, e o Atlas decide se precisa pesquisar, ler um arquivo ou abrir um aplicativo. O usuário não deveria precisar habilitar ferramentas uma a uma, configurar pastas para cada tarefa ou aprender nomes de comandos.

**Caso de regressão:** ao receber “Descreva Vingadores: Doomsday sem spoilers”, o Atlas não resolveu o pedido. O comportamento esperado é reconhecer que o assunto exige informação atual, pesquisar na mesma interação, consultar fontes confiáveis e responder em português com links. Não deve inventar detalhes, afirmar que pesquisou sem ter pesquisado ou encerrar na primeira falha recuperável. O mesmo comportamento precisa funcionar com outras perguntas atuais, não só com esse filme.

## P0. Iniciativa e qualidade antes de trocar o modelo

- Reproduzir o caso no app e separar quatro causas possíveis: a ferramenta não estava disponível para o perfil, o modelo não decidiu chamar a busca, o buscador falhou ou a resposta ignorou as fontes. O MVP já tem busca e leitura de páginas; o problema relatado não comprova qual etapa falhou.
- Adotar uma política de busca automática para fatos atuais e perguntas que o Atlas não consegue responder com segurança. O orquestrador deve poder iniciar uma busca pública mesmo se o modelo não emitir uma chamada de ferramenta. Perguntas que não precisam de pesquisa não devem gerar chamadas desnecessárias.
- Ler os resultados, citar as fontes relevantes e tentar outra fonte ou estratégia se a primeira falhar. Se o acesso realmente não funcionar, dizer o que não foi possível confirmar, sem inventar.
- Comparar o Qwen local atual com pelo menos um modelo remoto gratuito elegível usando os mesmos casos: precisão, decisão de buscar, uso das fontes, latência e acerto em chamadas de ferramentas. Um modelo melhor ajuda, mas não substitui o fluxo de busca.

## P0. Interface limpa: Atlas e agentes

- **Tela inicial:** abrir direto na conversa com o Atlas. A navegação principal tem dois destinos, **Atlas** e **Agentes**. Dar espaço à conversa e ao campo de mensagem; remover botões sem função no fluxo principal e recolher configurações avançadas, permissões e diagnóstico em um menu secundário.
- **Atlas:** o usuário só conversa. O app escolhe e troca automaticamente entre opções gratuitas elegíveis e modelos locais, sem seletor nem aviso rotineiro de troca na conversa. Nunca cair em um provedor pago. Se uma falha impedir a tarefa, mostrar o problema em linguagem simples; os detalhes técnicos ficam no diagnóstico.
- **Agentes:** listar por nome e especialidade, não por histórico de chats. Em **Criar agente**, escolher nome, integração (ChatGPT, Codex ou Claude, conforme conexões oficiais disponíveis) e modelo. Instruções e skills ficam acessíveis sem dominar o formulário. No cabeçalho de um agente, um seletor compacto mostra só o nome do modelo (por exemplo, “GPT Solo”) e abre a lista em um clique. Trocar o modelo não apaga o histórico nem muda a identidade do agente.
- **Ferramentas prontas:** Atlas e os agentes começam com o conjunto comum de ferramentas locais habilitado para tarefas autorizadas, sem configurar permissões uma a uma. Reutilizar a autorização persistente e revogável do P2. Usar um provedor externo não amplia o acesso dele a arquivos e segredos; manter confirmação para ações destrutivas ou sensíveis.
- **Direção visual:** usar o [Grok Bot](https://grok.com/news/introducing-grok-bot) (não o Grok de chat) como referência para organizar a experiência por agentes. As [capturas oficiais do Grok Bot](https://play.google.com/store/apps/details?hl=en&id=ai.x.grok.bot) são referência visual mobile, não uma especificação do desktop. Aplicar as diretrizes de [layout](https://developer.apple.com/design/human-interface-guidelines/layout) e [tipografia](https://developer.apple.com/design/human-interface-guidelines/typography) da Apple: hierarquia curta de tamanhos e pesos, fonte do sistema, espaçamento consistente, bom contraste e controles secundários revelados só quando necessários. Adaptar ao Linux sem copiar identidade visual ou assets.

## P1. Roteamento automático entre modelos gratuitos e locais

- Manter um contrato de provedores no backend Rust. O Atlas continua sendo o mesmo assistente ao trocar de modelo; perfil, histórico e memória pertencem ao app.
- Selecionar por capacidade, qualidade medida, disponibilidade, privacidade e custo. Para consultas públicas elegíveis, considerar um modelo remoto gratuito se ele se sair melhor; para arquivos e conteúdo privado, manter processamento local por padrão. Se um provedor cair ou atingir o limite, migrar automaticamente entre opções elegíveis, com tentativas limitadas, cancelamento e sem repetir ações já executadas.
- O modo gratuito nunca deve cair silenciosamente em uma API paga. A interface escolhe o motor sozinha e mantém provedor, motivo da troca e falhas em um painel opcional. Conexões que exigem autenticação usam o fluxo oficial, sem copiar credenciais de outros aplicativos.
- Começar com um endpoint remoto oficialmente autorizado, um modelo local e um provedor simulado para testar indisponibilidade e limite. Não depender de acesso gratuito permanente nem reutilizar endpoints não documentados.

### Referências verificadas em 21/12/2026

- [OpenCode: catálogo e seleção de modelos](https://opencode.ai/docs/models/) e [modelos do Console](https://opencode.ai/docs/console/models/). O OpenCode combina catálogo, integrações e configuração local; o Console documenta um gateway compatível com OpenAI. O catálogo lista **DeepSeek V4.1 Flash 1214 Free** (`deepseek-v4.1-flash-free`) como gratuito por tempo limitado. É uma oferta via OpenCode, não uma garantia de gratuidade na API direta do DeepSeek nem de que o endpoint aceita uso por apps de terceiros sem credenciais. Confirmar regras, disponibilidade e preço antes de implementar.
- [9Router: Combos](https://github.com/decolua/9router/blob/master/gitbook/content/en/features/combos.md). O roteador documenta listas ordenadas com troca automática diante de limite ou erro transitório. Usar esse padrão como referência para o backend, sem tornar o 9Router uma dependência do produto. Nenhum desses serviços foi testado neste handoff.

## P2. Usar o Linux pelo chat

- Dar ao Atlas autorização persistente para tarefas comuns do próprio usuário: pesquisar na internet, localizar e ler arquivos solicitados, listar e abrir aplicativos, abrir o navegador e navegar. O objetivo não é pedir aprovação por clique, por pasta ou por sessão. A autorização precisa ser clara e revogável, sem exigir uma tela de configuração para cada ferramenta.
- Expandir em etapas: primeiro pesquisa, arquivos e abertura direta de aplicativos; depois navegação no navegador e controle de janelas, cliques e digitação em aplicativos. Validar separadamente em X11 e Wayland. Não exigir privilégios administrativos.
- Manter a decisão de executar no backend local, não no texto do modelo nem no conteúdo de páginas e arquivos. Permissão para usar o computador não autoriza expor senhas, enviar arquivos pessoais a provedores externos, apagar dados definitivamente ou confirmar ações externas sensíveis. Pedir confirmação para essas ações, não para passos comuns da tarefa.

## Próxima entrega

A primeira fatia deve passar pela interface real:

1. Uma pergunta atual, sem mencionar ferramenta, dispara busca e recebe uma resposta com fontes verificáveis. A mesma regra funciona para um segundo assunto.
2. Uma falha simulada de quota troca de modelo sem cobrar, apagar o contexto ou repetir ações. Uma tarefa com conteúdo privado permanece local.
3. “Abra o navegador” e “Encontre este arquivo de teste e me diga o que tem nele” funcionam no perfil autorizado sem pedir que o usuário selecione uma ferramenta ou cadastre pastas manualmente.
4. No app desktop, abrir, conversar com o Atlas e criar um agente sem passar por configurações avançadas. Trocar o modelo do agente pelo cabeçalho sem perder o histórico. Comparar a densidade visual antes e depois e validar legibilidade, navegação por teclado e ausência de cortes na menor janela suportada.

Para a interface, começar em `src/App.vue` e `src/style.css`. Para o runtime, continuar em `src-tauri/src/local.rs`, `src-tauri/src/runtime.rs`, `src-tauri/src/tools.rs` e `src-tauri/src/profile.rs`. As fronteiras atuais estão em [Arquitetura](docs/architecture.md) e [Agentes e ferramentas](docs/agents-and-tools.md). Este handoff registra trabalho futuro; não altera o comportamento do MVP.
