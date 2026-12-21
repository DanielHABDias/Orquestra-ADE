# Agentes, personalização e ferramentas

## Identidades contínuas

Há um assistente principal, inicialmente Atlas, e os agentes que você criar. Em Personalizar, cada um possui nome, personagem, imagem própria opcional, instruções, conexão/modelo, vínculos de skills e permissões. Renomear ou trocar o personagem não cria outra identidade nem apaga sua memória. O identificador interno do principal permanece `sol` por compatibilidade com o primeiro banco; esse identificador não é o nome apresentado nem uma conexão com ChatGPT.

A navegação mostra agentes. Cada agente retoma seu próprio fio de mensagens, sem criar novas conversas descartáveis. As mensagens antigas do MVP continuam preservadas no banco e passam a integrar o histórico do principal. Novos turnos são acrescentados por transação; não sobrescrevem o histórico inteiro.

O principal admite somente execução local ou demonstração nesta versão. Agentes podem ter configuração Claude, Codex e OpenCode com o nome de modelo escolhido pelo usuário. Esses conectores ainda dependem de integração/autenticação; a aplicação informa isso e não executa outro modelo no lugar.

## Memória

- SQLite e FTS5 guardam lembranças e mensagens com proprietário por agente.
- Qwen3-Embedding-0.6B Q8_0, via localhost, gera vetores de 1024 dimensões. O encoder é independente do modelo de conversa.
- As fontes são lembranças explícitas e mensagens do usuário. O índice é atualizado em segundo plano após guardar dados e também pelo botão de atualização na memória.
- Busca semântica e textual recuperam trechos com orçamento limitado para o modelo pequeno. Isso não é lembrança perfeita nem extração automática de todos os fatos por LLM.
- Vetores incluem identidade do encoder/versão. Alterar o encoder requer novo identificador e reindexação; não se deve misturar dimensões ou espaços vetoriais.
- Exclusão de uma lembrança remove seu índice textual e seus vetores. Conteúdo ainda presente no histórico pode continuar sendo recuperado por essa outra fonte.

## Ferramentas disponíveis

| Ferramenta                 | Permissão                     | Comportamento                                                                                                                                                               |
| -------------------------- | ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Listar pasta / ler arquivo | Arquivos e pastas autorizadas | Caminho real precisa ficar dentro das raízes liberadas; resolve links simbólicos. Texto UTF-8, arquivo até 128 KB, retorno limitado. Arquivos de credenciais não são lidos. |
| Pesquisar / ler página     | Internet                      | Pesquisa pública e páginas HTTPS. Retorna fontes e texto; páginas podem bloquear leitura. Endereços privados/locais são recusados pelo leitor web.                          |
| Listar / abrir aplicativo  | Aplicativos                   | Lista desktop entries instaladas e abre pelo identificador. A solicitação da IA para abrir aguarda confirmação. Não executa shell arbitrário.                               |
| Capturar tela              | Tela                          | Requer confirmação quando solicitado pela IA. Funciona neste Zorin/X11 com GTK Python e mostra a imagem ao usuário. O modelo atual não interpreta essa imagem.              |
| Delegar tarefa             | Principal                     | Chama um agente criado pelo usuário, com o modelo local configurado nele. Guarda a tarefa/resposta no agente. Conexão externa não integrada retorna erro explícito.         |

As permissões começam desativadas. Para ler uma pasta, libere Arquivos no perfil e informe seus caminhos autorizados, uma raiz por linha. Para testar manualmente, abra Ferramentas e escolha a ação; clicar em Executar autoriza a ação selecionada, conforme indicado na interface.

No chat, chamadas nativas de ferramenta do modelo são mediadas pelo backend. Pedidos explícitos como `Use a ferramenta read_file ...` usam extração estruturada de argumentos por JSON Schema, com o mesmo controle de permissões e confirmações. Citações, explicações ou negações do nome de uma ferramenta não ativam esse caminho explícito. Se os argumentos não forem válidos, a ação não é executada.

Abrir aplicativos e capturar a tela, quando solicitados pela IA, gera uma aprovação dentro da mensagem. Recusar ou cancelar encerra a solicitação; uma resposta atrasada não pode reabrir a execução. Permissões são verificadas novamente antes da ação.

## Limites de execução

Até quatro etapas por resposta, timeout de 180 segundos e contexto reduzido. O modelo de conversa atual recebe até 1800 caracteres das instruções do perfil, seis mensagens recentes com trechos de até 600 caracteres e lembranças selecionadas. O perfil completo permanece salvo; modelos maiores/conectores futuros precisarão de orçamento próprio. Resultados de ferramentas enviados ao modelo são abreviados a 3000 caracteres; a interface mostra um resultado maior, até o limite de cada ferramenta.

O modelo 1.5B é útil para validar o fluxo local, mas pode interpretar uma tarefa mal, escolher uma ferramenta inadequada ou recusar uma solicitação. Ferramentas manuais permitem testar a capacidade do aplicativo independentemente dessas limitações do modelo. Não há navegação visual autônoma, cliques, digitação entre aplicativos ou execução de skills nesta versão. A captura é uma base para uma futura conexão multimodal/controle visual, não uma promessa de equivalência completa ao Dot.
