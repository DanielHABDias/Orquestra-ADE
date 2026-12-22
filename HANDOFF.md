# Handoff do Orquestra ADE

Atualizado em 22/12/2026. Código, instalação e `main` estão na mesma versão.

## O que funciona

- **Atlas**: comandos diretos, ferramentas em cadeia, controle de janelas, leitura da tela, lembretes, voz, pesquisa com fontes e delegação.
- **Agentes**: `AGENTS.md` por agente, skills importadas, subagentes visíveis, rotinas, fluxos e Codex em pasta de trabalho.
- **Interface**: conversas em paralelo por agente, painel Equipe, Markdown e temas claro e escuro.

Detalhes em [assistente](docs/assistente.md), [arquitetura](docs/architecture.md), [fluxos](docs/fluxos.md) e [NVIDIA](docs/nim.md).

## Evidência

- 47 testes Rust e 10 de interface.
- Janela real com provedor simulado: cadeia de ferramentas, recusa, equipe em etapas, rotina, lembrete e Calculadora operada de verdade.
- Regressões de NIM, delegação e fluxos.
- Codex real criou um arquivo na pasta de trabalho, pela linha de comando com os argumentos do app.
- Voz sintética transcrita com a palavra “Atlas”.

## Falta validar

1. Modo assistente com o Nemotron real. O perfil de teste não acessa a chave do cofre, por proteção.
2. Imagem da tela no Nemotron. Se for recusada, o Atlas segue só com o texto lido.
3. Mãos livres com microfone físico.
4. Claude Code: o CLI não está instalado neste Linux.
5. Wayland: tela e janelas funcionam só em X11.

## Próximas melhorias

- Gmail e Agenda.
- Conversa em grupo com vários agentes.
- Fluxos com ramificação geral e paralelismo.

## Regras

- Um app, um Atlas, o mesmo atalho. Preservar banco, histórico e perfis.
- Chave NVIDIA só no cofre do Linux. Sem rodízio de chaves e sem troca automática para API paga.
- Envio de conteúdo pessoal só com escolha explícita. Não apresentar simulação como chamada real.
- Manter o Qwen local até o item 1 ser validado.
- OpenUltron é Apache-2.0: portar com atribuição. OpenBot é não comercial: reimplementar, sem copiar código ou arte.

## Compilar e instalar

```bash
npm run tauri -- build --debug --no-bundle
```

```bash
python3 scripts/install-desktop.py
```
