# Handoff: tornar o Atlas um assistente de verdade

## Entregue em 21/12/2026

A [simplificação do desktop](https://github.com/DanielHABDias/Orquestra-ADE/commit/003ce33ee31fe32df3a0292c9d90d0b8e381d808) está na main e foi instalada no Linux. O atalho da área de trabalho e o favorito do GNOME abrem o binário novo; banco, perfis e identificador do favorito foram preservados. O ícone manteve símbolo e cores, com os cantos brancos levemente arredondados.

- A janela abre direto no Atlas. **Agentes** permite listar e criar agentes sem escolher preset. Memória, testes e demais controles técnicos ficam em **Configurações**, fora da conversa.
- A conversa aceita arquivo e foto; fotos passam por OCR local, não por interpretação visual geral. O ditado usa Whisper local e deixa o texto editável antes do envio. O teste usou uma fonte de áudio de teste, não o microfone físico. A ponte de transcrição atual usa `speech.py`; evitar expandir essa dependência ao evoluir o app.
- A configuração do agente reúne especialidade, descrição e instruções. O backend gera um documento único a partir do perfil. A troca de modelo local foi validada com um catálogo de dois modelos simulados: preservou o histórico e usou o escolhido no turno seguinte.
- Validação: 4 testes TypeScript, 13 testes Rust e 2 testes de ponta a ponta no desktop instalado. O Qwen real recebeu um arquivo; também foram verificados OCR, ditado, teclado e a janela de 760 × 600.

## Prioridade agora

O Atlas é a função principal do Orquestra ADE. Com a interface básica já simplificada, a prioridade é fazer o Atlas responder melhor e agir dentro do pedido, sem voltar a expor a configuração técnica na conversa. Chamada de voz ao vivo, novos avatares e opções secundárias ficam para depois. A experiência desejada é a de um assistente local: o usuário diz o que quer, e o Atlas decide se precisa pesquisar, ler um arquivo ou abrir um aplicativo. O usuário não deveria precisar habilitar ferramentas uma a uma, configurar pastas para cada tarefa ou aprender nomes de comandos.

**Caso de regressão:** ao receber “Descreva Vingadores: Doomsday sem spoilers”, o Atlas não resolveu o pedido. O comportamento esperado é reconhecer que o assunto exige informação atual, pesquisar na mesma interação, consultar fontes confiáveis e responder em português com links. Não deve inventar detalhes, afirmar que pesquisou sem ter pesquisado ou encerrar na primeira falha recuperável. O mesmo comportamento precisa funcionar com outras perguntas atuais, não só com esse filme.

## P0. Iniciativa e qualidade antes de trocar o modelo

- Reproduzir o caso no app e separar quatro causas possíveis: a ferramenta não estava disponível para o perfil, o modelo não decidiu chamar a busca, o buscador falhou ou a resposta ignorou as fontes. O MVP já tem busca e leitura de páginas; o problema relatado não comprova qual etapa falhou.
- Adotar uma política de busca automática para fatos atuais e perguntas que o Atlas não consegue responder com segurança. O orquestrador deve poder iniciar uma busca pública mesmo se o modelo não emitir uma chamada de ferramenta. Perguntas que não precisam de pesquisa não devem gerar chamadas desnecessárias.
- Ler os resultados, citar as fontes relevantes e tentar outra fonte ou estratégia se a primeira falhar. Se o acesso realmente não funcionar, dizer o que não foi possível confirmar, sem inventar.
- Comparar o Qwen local atual com pelo menos um modelo remoto gratuito elegível usando os mesmos casos: precisão, decisão de buscar, uso das fontes, latência e acerto em chamadas de ferramentas. Um modelo melhor ajuda, mas não substitui o fluxo de busca.

## Direção de interface: Atlas e agentes

- **Tela inicial:** abrir direto na conversa com o Atlas. A navegação principal tem dois destinos, **Atlas** e **Agentes**. Dar espaço à conversa e ao campo de mensagem; remover botões sem função no fluxo principal e recolher configurações avançadas, permissões e diagnóstico em um menu secundário.
- **Atlas:** o usuário só conversa. O app escolhe e troca automaticamente entre opções gratuitas elegíveis e modelos locais, sem seletor nem aviso rotineiro de troca na conversa. Nunca cair em um provedor pago. Se uma falha impedir a tarefa, mostrar o problema em linguagem simples; os detalhes técnicos ficam no diagnóstico.
- **Agentes:** manter a lista por nome e especialidade, não por histórico de chats. A criação não exige preset. Integrar ChatGPT, Codex e Claude apenas por interfaces oficiais disponíveis; hoje o seletor é local. Manter configuração em tela própria: descrição, especialidade, integração, skills e instruções. Os adaptadores devem consumir o mesmo documento canônico e traduzi-lo para o formato documentado de cada provedor, sem manter cópias concorrentes. O seletor compacto no cabeçalho é exclusivo dos agentes; trocar de modelo não apaga o histórico nem muda a identidade do agente.
- **Ferramentas prontas:** novos perfis têm internet e aplicativos habilitados por padrão. Arquivos e tela continuam desabilitados fora dos fluxos autorizados; operações sensíveis continuam sujeitas à política do backend. Completar a autorização persistente e revogável do P2 para o usuário não ter que configurar cada ferramenta. Usar um provedor externo não amplia seu acesso a arquivos ou segredos.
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

Validar as próximas mudanças pelo mesmo atalho instalado que o usuário abre:

1. Uma pergunta atual, sem mencionar ferramenta, dispara busca e recebe uma resposta com fontes verificáveis. A mesma regra funciona para um segundo assunto.
2. Uma falha simulada de quota troca de modelo sem cobrar, apagar o contexto ou repetir ações. Uma tarefa com conteúdo privado permanece local.
3. “Abra o navegador” e “Encontre este arquivo de teste e me diga o que tem nele” funcionam no perfil autorizado sem pedir que o usuário selecione uma ferramenta ou cadastre pastas manualmente.
4. Integrar o primeiro provedor oficial e garantir que ele recebe as instruções canônicas e as skills autorizadas. Trocar de modelo sem perder histórico e sem afetar as capacidades já validadas no app instalado.

Para a interface, começar em `src/App.vue` e `src/style.css`. Para o runtime, continuar em `src-tauri/src/local.rs`, `src-tauri/src/runtime.rs`, `src-tauri/src/tools.rs` e `src-tauri/src/profile.rs`. As fronteiras atuais estão em [Arquitetura](docs/architecture.md) e [Agentes e ferramentas](docs/agents-and-tools.md). Para anexos, OCR e ditado, ver [IA local](docs/local-ai.md).
