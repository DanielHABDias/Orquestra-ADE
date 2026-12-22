# Janelas e leitor do Atlas no Linux

Os pedidos abaixo usam a conversa do Atlas, inclusive com Nemotron selecionado. O fluxo local aceita a mensagem direta sem anexo. O modelo não escolhe o destino e não recebe a URL, a lista de janelas ou o texto da página. Os pedidos e recibos aparecem no histórico local. Use só endereços públicos e sem segredos.

## Como usar

1. Peça “Abra https://example.org/”. Confira o endereço completo e permita a abertura. O leitor mostra a origem e o texto disponível. O Atlas informa o código do leitor e, em X11, o número da janela.
2. Peça “Amplie o leitor 123456789abc” usando o código exibido na conversa. Confira o código e o endereço antes de aprovar. A ampliação é de 25 pontos percentuais até 200%. Cada leitor tem seu próprio canal de controle. Feche a janela para encerrar o leitor.
3. Em X11, peça “Liste as janelas” ou “Identifique a janela 123” com o número correto. Para mudar o foco, peça “Foque a janela 123”. Confira a classe do aplicativo, o número e o PID antes de confirmar. A lista não inclui títulos de documentos.

## Limites e segurança

- O foco externo requer X11, GdkX11 e libwnck 3. O adaptador confere XID, classe e PID antes da ação e confirma a janela ativa depois. Essa identificação operacional não autentica clientes X11 maliciosos. Nenhuma tecla, clique global, captura de tela ou leitura de campo faz parte desse caminho. Em Wayland o Atlas recusa listagem, foco e manipulação externa. A seleção de janela fica com o usuário.
- O leitor usa GTK 3, WebKitGTK 4.1 efêmero e Python GI. Uma requisição HTTPS na porta 443 valida os IPs e fixa a resolução. O leitor recusa redirecionamentos, credenciais, parâmetros, fragmentos e destinos privados. Não abre o perfil pessoal do navegador. O documento exibido é reconstruído como texto escapado, sem JavaScript, sub-recursos, formulários, navegação por links ou acesso a outras abas. O limite é 512 KiB recebidos, 30 mil caracteres exibidos e quatro leitores simultâneos. Páginas dinâmicas podem ficar incompletas.
- O controle de ampliação usa a ação de acessibilidade ATK de um botão nativo específico do leitor. O canal privado ligado ao processo selecionado não busca o objeto global em foco. O Atlas só confirma sucesso ao observar a mudança de zoom. Sem o suporte necessário ele informa falha. Não ativa AT-SPI globalmente, não instala extensões e não altera o navegador ou o sistema.
- O Rust bloqueia chamadas do modelo e a invocação por ferramenta manual. A aprovação expira em 120 segundos. Uma reserva por execução impede repetição após despacho. Uma janela fechada ou trocada não é substituída pela atual.

## Implementação e evidências

Referência comportamental do OpenUltron, Apache-2.0, revisão 655b514d8ec42af41abf13d066d8156e2bfff2e7. Consultados [focus](https://github.com/codeWithNitish01/OpenUltron/blob/655b514d8ec42af41abf13d066d8156e2bfff2e7/src/ultron/server/desktop_control.py#L200) e [BrowserNavigateTool.execute](https://github.com/codeWithNitish01/OpenUltron/blob/655b514d8ec42af41abf13d066d8156e2bfff2e7/src/ultron/tools/browser.py#L91). Implementação Linux independente em src-tauri/src/desktop.rs, windows.py, reader.rs e reader.py. Autorização em local.rs, lib.rs e tools.rs. [Licença](licenses/OpenUltron-LICENSE) e [avisos](licenses/OpenUltron-NOTICE).

Teste reproduzível com scripts/smoke-desktop.py --reader --with-nim-fixture e o adaptador do Exec do atalho instalado. Duas janelas reais com example.org, perfil temporário, provedor NIM simulado e nenhuma chamada ao provedor. O teste mantém a segunda janela em foco enquanto amplia a primeira. Também verifica recusas, identidade divergente, bloqueio de ferramenta manual e a condição de Wayland simulada. Não houve sessão Wayland real. Relatórios locais em work/reader-test/report.json e work/reader-final/report.json.
