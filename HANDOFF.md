# Handoff do Orquestra ADE

Atualizado em 22/12/2026. Código, instalação e `main` estão na mesma versão.

## O que funciona

- **Chamada com o Atlas**: depois de iniciar, tudo o que a pessoa fala vira ação na tela. Janela flutuante sobre os outros programas, “sim” ou “não” por voz, “pare” ou Esc duas vezes para interromper. Voz natural offline e reconhecimento da voz do dono (Configurações → Ensinar minha voz).
- **Atlas**: comandos diretos, ferramentas em cadeia com Claude ou Nemotron, controle de janelas por acessibilidade e por imagem, câmera, notícias, energia, lembretes, pesquisa com fontes e delegação.
- **Agentes**: `AGENTS.md`, skills importadas, subagentes visíveis, conversa em grupo, rotinas, fluxos com trabalho em paralelo, Claude e Codex em pasta de trabalho.
- **Interface**: só as áreas internas rolam, conversas em paralelo, painel Equipe, temas claro e escuro, login do Claude nas Configurações.

Detalhes em [assistente](docs/assistente.md), [integrações](docs/integracoes-atlas.md), [arquitetura](docs/architecture.md), [fluxos](docs/fluxos.md) e [NVIDIA](docs/nim.md).

## Evidência

- 56 testes Rust e 14 de interface.
- Janela real com provedores simulados: `scripts/smoke-assistente.py`, sem opções, com `--calculator`, `--claude` e `--call` (chamada inteira com fala sintética).
- `--call --owner`: ensina a voz, ignora outra e interrompe a voz natural.
- Claude real pela assinatura, com `--call --live`: operou a Calculadora e escreveu no Editor de Texto em menos de 10 s cada.
- CLI real do Claude contra API simulada: ferramentas do Atlas, recusa, pasta de trabalho e isolamento.

## Falta validar

1. Chamada com microfone, caixas de som e voz humana. O filtro de eco só foi testado com texto.
2. Gmail e Agenda com os conectores reais da conta. O filtro de leitura usa os nomes das ferramentas em `claude_code.rs`.
3. Modo assistente e imagem da tela com o Nemotron real.
4. Câmera, desligar, reiniciar, suspender e abertura automática: implementados, sem execução real.
5. Wayland: tela e janelas funcionam só em X11.

## Próximas melhorias

- Fluxos com ramificação geral.
- Do OpenUltron, ficaram de fora: Telegram, app Android, navegador próprio, autoedição de código e caça a falhas.

## Regras

- Um app, um Atlas, o mesmo atalho. Preservar banco, histórico e perfis.
- Chave NVIDIA só no cofre do Linux. Sem rodízio de chaves e sem troca automática para API paga.
- Envio de conteúdo pessoal só com escolha explícita. Não apresentar simulação como chamada real.
- Manter o Qwen local, salvo pedido da pessoa.
- Testes de janela em tela virtual com dados próprios (`XDG_*`). Nunca apagar recursivamente a pasta de uma sessão com portais: eles montam o HOME dentro dela.
- OpenUltron é Apache-2.0: portar com atribuição. OpenBot é não comercial: reimplementar, sem copiar código ou arte.

## Compilar e instalar

Os modelos de voz (90 MB) são opcionais e conferidos por hash:

```bash
python3 scripts/install-voices.py
```

```bash
npm run tauri -- build --debug --no-bundle
```

```bash
python3 scripts/install-desktop.py
```
