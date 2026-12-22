# Handoff do Orquestra ADE

Atualizado em 22/12/2026. Código, instalação e `main` estão na mesma versão.

## O que funciona

- **Atlas**: comandos diretos, ferramentas em cadeia com Claude ou Nemotron, controle de janelas, leitura da tela, lembretes, voz, pesquisa com fontes e delegação.
- **Agentes**: `AGENTS.md`, skills importadas, subagentes visíveis, conversa em grupo, rotinas, fluxos com trabalho em paralelo, Claude e Codex em pasta de trabalho.
- **Interface**: só as áreas internas rolam, conversas em paralelo, painel Equipe, temas claro e escuro, login do Claude nas Configurações.

Detalhes em [assistente](docs/assistente.md), [integrações](docs/integracoes-atlas.md), [arquitetura](docs/architecture.md), [fluxos](docs/fluxos.md) e [NVIDIA](docs/nim.md).

## Evidência

- 51 testes Rust e 11 de interface.
- Janela real com provedores simulados: `scripts/smoke-assistente.py`, sem opções, com `--calculator` e com `--claude`.
- CLI real do Claude contra API simulada: ferramentas do Atlas, recusa, pasta de trabalho e isolamento.
- Voz sintética: comandos comuns transcritos corretamente com a palavra “Atlas”.

## Falta validar

1. Claude com a assinatura real. Falta a pessoa entrar em Configurações → Conta Claude.
2. Gmail e Agenda com os conectores reais da conta. O filtro de leitura usa os nomes das ferramentas em `claude_code.rs`.
3. Modo assistente e imagem da tela com o Nemotron real.
4. Mãos livres com microfone físico.
5. Wayland: tela e janelas funcionam só em X11.

## Próximas melhorias

- Fluxos com ramificação geral.
- Enviar e-mail e criar eventos, com confirmação.

## Regras

- Um app, um Atlas, o mesmo atalho. Preservar banco, histórico e perfis.
- Chave NVIDIA só no cofre do Linux. Sem rodízio de chaves e sem troca automática para API paga.
- Envio de conteúdo pessoal só com escolha explícita. Não apresentar simulação como chamada real.
- Manter o Qwen local até o item 1 ou o 3 ser validado.
- OpenUltron é Apache-2.0: portar com atribuição. OpenBot é não comercial: reimplementar, sem copiar código ou arte.

## Compilar e instalar

```bash
npm run tauri -- build --debug --no-bundle
```

```bash
python3 scripts/install-desktop.py
```
