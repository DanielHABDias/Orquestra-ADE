# Fluxos do Orquestra ADE

Abra **Configurações → Fluxos** ou **Agentes → Ver todos → Fluxos**. Escolha **Novo fluxo**. O canvas começa vazio.

1. Dê um nome ao fluxo e escreva a entrada. Para voltar ao campo, clique em Início ou numa área vazia.
2. Adicione Início, Chat, revisões e Fim na barra. Arraste os cartões para organizá-los. Um Chat ou agente revisor usa um perfil local ativo. Informe a mensagem ou os critérios no painel lateral.
3. Ligue a porta direita à porta esquerda do destino, por arraste ou dois cliques. A saída inferior de uma revisão permite devolver o material a um Chat anterior. Clique numa ligação para desconectar. A ordem de inserção e as coordenadas não determinam a sequência.
4. Salve e execute. Também é possível digitar `/fluxo Aviso interno` no Atlas para abrir um fluxo de nome único e conferir a entrada antes de clicar em **Executar**. O comando sem nome abre a lista.
5. Em uma revisão manual, aprove ou envie o parecer para ajuste. Cada revisão permite de uma a três devoluções conforme o limite do fluxo. Sem retorno disponível, uma rejeição automática exige intervenção humana. A aprovação preserva o texto recebido e anexa o parecer à parte.
6. Inspecione os cartões para ver entradas, entregas e erros. Clique nas linhas para consultar o material transferido. Use o seletor de execuções para rever o grafo e as passagens anteriores. Interromper permite retomar. Encerrar arquiva a tentativa e libera a edição.

Cada fluxo admite até 24 nós no editor, com uma sequência principal entre Início e Fim e ciclos de devolução explícitos. Um nó Chat aceita até três agentes extras em paralelo. Todos recebem a mesma entrada e as entregas seguem juntas. Esta versão não executa ferramentas, publicações, ramificações gerais ou nós de skills. O histórico enviado ao modelo é resumido. A entrega atual é preservada inteira ou o nó informa que o contexto é insuficiente.

A biblioteca e as execuções ficam em workflows-v2.json no diretório de dados do app. O arquivo é substituído atomicamente ao salvar, voltar à lista, fechar o editor ou registrar etapas. Há limite de 32 MB para a biblioteca. A sequência anterior em workflow-v1.json é importada quando a biblioteca ainda não existe. O arquivo anterior permanece intacto. Uma execução em andamento volta pausada após reiniciar.

## Validação no Linux

Build instalado 0acf47cda95a8e1152fafc6e0a2337029cac19a8. Testes pelo Exec do atalho e perfis temporários, sem dados pessoais.

- work/graph-local/report.json contém 14 verificações com Qwen real. O aviso da reunião de leitura na sala A às 15h percorreu os dois agentes, a revisão manual e o Fim.
- work/graph-fixture-final/report.json contém 21 verificações com respostas locais controladas. Incluem devolução automática e manual, limite de ciclos, erro, interrupção, retomada e histórico.
- work/graph-import/report.json contém quatro verificações de importação e reabertura de uma revisão pendente sintética.
- Os modos local e fixture de scripts/smoke-desktop.py usam a opção --workflow. O modo local depende da resposta do modelo. A versão com servidor simulado controla os pareceres e as falhas.
