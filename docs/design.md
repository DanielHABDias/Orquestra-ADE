# Identidade visual e personagens

## Direção

Materiais, tipografia e controles seguem a linguagem da [Apple](https://developer.apple.com/design/human-interface-guidelines/): neutros claros, azul como cor de ação, listas agrupadas em cartões, botões em cápsula, interruptores verdes e barra superior translúcida. A organização se inspira no OpenBot, com desenho e código próprios: trilho de áreas à esquerda, lista de agentes com especialidade e última mensagem, e conversa em balões.

- **Trilho** (`.rail`): Conversas, Agentes, Fluxos, Skills, Rotinas e Ajustes. O número em Conversas conta agentes com novidades.
- **Painel** (`.pane`): folha arredondada sobre o fundo da janela. A lista de agentes só aparece em conversas e perfis.
- **Cores**: variáveis no início de `src/style.css`. `--fill` recebe texto branco, `--accent` é para texto e contorno, `--call` é exclusivo da chamada.
- **Tema**: Sistema, Claro ou Escuro em Ajustes → Aparência.

Nome e personagem são editados no perfil da identidade selecionada.

## Catálogo de personagens

`src/Avatar.vue` contém o componente de avatares e seis personagens vetoriais originais, desenhados no próprio código: Puff (rosa), Brasa (laranja), Broto (verde), Cosmo (lilás), Pixel (azul) e Pêssego (amarelo). Eles continuam legíveis nos ícones pequenos da lista. A opção Cerâmica reutiliza o personagem 3D original já gerado para o MVP, salvo em `src/assets/sol-companion.png` (o app usa a versão reduzida `companion-384.png`); o nome desse arquivo é legado e não define o nome do assistente.

O usuário também pode enviar uma imagem PNG, JPEG ou WebP de até 1 MB. A imagem pessoal fica no perfil do banco local, fora do Git. Assistente e agentes usam o mesmo componente visual, mas a personalização e a memória pertencem a identidades diferentes.

## Nova logo do aplicativo

- Marca original laranja entrelaçada, com quatro laços e espaço negativo central, sobre fundo branco.
- Inspiração solicitada: a cor quente do Claude e a geometria entrelaçada familiar no ChatGPT, em um desenho próprio da Orquestra ADE.
- Asset do projeto: `src/assets/orquestra-logo.png`.
- Ferramenta de criação: `image_gen` integrada; não foi usada CLI/API key.
- Ícones Linux em `src-tauri/icons/`, gerados pelo comando de ícones do Tauri.
- Aplicação na marca da barra lateral, no executável e nos atalhos da barra/área de trabalho.

### Prompt final da logo

Design ONE polished original app icon for a Linux desktop AI orchestration application called Orquestra ADE. Square icon, pure white background edge to edge. Center a single bold warm orange (#E9783E) interwoven abstract symbol, no words or letters. A beautiful rounded orbital flower made from FOUR interlocking continuous ribbon loops with a small diamond-shaped white negative space at its center, subtle rotational motion and generously rounded geometric curves. Convey collaborative intelligence and several agents working as one. The requested design direction combines the warm orange personality of Claude and the elegant interwoven geometry familiar in ChatGPT branding, but draw a DISTINCT ORIGINAL FOUR-LOOP mark, not the OpenAI six-loop knot, not the Anthropic sunburst, no existing brand marks. Precise flat vector-like shapes, no gradients, no 3D, no shadows, no texture, strong small-size legibility, quiet sophisticated Apple-level app icon finish. Symbol occupies about 67 percent of the square with generous symmetrical white padding. All orange regions must have crisp clean edges. White opaque background. Production-ready app icon.
