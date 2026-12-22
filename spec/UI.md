# Especificação de UI — XCution

Grama visual: dark + neon crimson, inspirada em apps de chat modernos (referência estudada: capturas do Gemini), mas com layout, formas, bordas e identidade próprios do XCution. Nada de código, assets ou marca do Gemini.

## Paleta

| Token | Hex | Uso |
|---|---|---|
| BG | `#0A0A0C` | Fundo geral |
| SURFACE | `#141418` | Cards, composer, bolhas do assistente |
| SURFACE_2 | `#1B1B22` | Hover, campos, botões inativos |
| SURFACE_3 | `#262631` | Bordas, hover forte |
| CRIMSON | `#FF2E4D` | Ação primária, seleção, logo |
| CRIMSON_LIGHT | `#FF6B81` | Hover primário, gradiente |
| CRIMSON_SOFT | `#B31F3A` | Bordas em hover |
| CRIMSON_DIM | `#4A0E1C` | Fundo de seleção/bolha do usuário |
| TEXT | `#F2F2F5` | Texto principal |
| MUTED | `#9A9AA8` | Texto secundário |
| FAINT | `#5E5E6C` | Labels de seção, hints |
| OK / WARN / DISABLED | `#3DD68C` / `#F5B83D` / `#4A4A56` | Status de modelo |

## Telas

### 1. Principal (Chat / Trabalhos)
- **Top bar**: botão menu (40 px), wordmark "XCution", pill do modelo atual à direita + avatar circular "X".
- **Segmento** acima do composer: `Chat` | `Trabalhos` em pills (só o ativo tem borda/fundo crimson).
- **Empty state**: logo X (76 px), título "O que vamos construir hoje?", subtítulo local-first, chips de sugestão, card com resumo do aparelho (RAM, armazenamento, tier).
- **Chat**: bolhas do usuário à direita (`CRIMSON_DIM`, canto inferior direito reto 4 px), do assistente à esquerda (`SURFACE`, canto superior esquerdo reto 4 px), scroll com stick-to-bottom.
- **Composer**: pill grande com borda `CRIMSON_SOFT` (raio 22), botão `+`, TextEdit multiline sem moldura, botão enviar circular crimson.
- **Trabalhos**: estado próprio com logo, descrição e chips de tarefas longas.

### 2. Drawer (SidePanel esquerdo, 304 px)
Blocos na ordem:
1. Header: "XCution", busca, fechar.
2. Itens livres: **Biblioteca**, **Plugins**, **Imagens**, **Personalizar**.
3. `MODELOS`: **Gerenciar modelos**, **Baixados (n)**.
4. `SKILLS`: **Skill Master** (indicador on/off), **Instaladas**.
5. `TRABALHOS`: **Novo trabalho**, **Últimos**.
6. `TODAS` com botão de filtro e lista de conversas.
7. Rodapé: engrenagem (Configurações), pill do modelo, pill **Chat**.

Removidos do drawer: Programado, Estudantes, Vídeos.

### 3. Configurações
Cards agrupados por seção:
- Topo: Modelo padrão, Skill Master.
- `PREFERÊNCIAS`: Tema, Contexto ("Nativo (sem corte)"), Precisão do KV ("Auto (q8 → q4)").
- `DADOS E PRIVACIDADE`: Histórico (Local), Exportar conversas, Limpar conversas.
- `SOBRE`: Versão, Privacidade, Licença.

### 4. Modelos
- Card do aparelho: tier, arquitetura, núcleos, RAM total/disponível, barra de armazenamento, aviso de contexto nativo.
- Lista agrupada por família. Cada card (92 px) mostra: nome, vendor/parâmetros/ativos/quantização/tamanho, linha de contexto (`ctx nativo`, KV MB/1k, pegada q8 e q4) e badge de status (`RODA`, `APERTADO`, `NÃO CABE AQUI`, `REQUER PC`).
- Modelos não habilitados ficam visíveis em cinza e não selecionáveis; toque mostra o motivo.
- Selecionado: fundo `CRIMSON_DIM` + borda `CRIMSON`.

### 5. Stubs (Fase 0)
Biblioteca, Plugins, Imagens, Personalizar, Skill Master e Instaladas abrem uma tela com botão voltar, logo, título e descrição do que entra na fase correspondente.

## Identidade
- Logo: "X" em dois traços crimson (um escuro→claro), losango externo translúcido, anel central. Desenhado via painter na UI e gerado em PNG/SVG em `branding/`.
- Ícones: todos desenhados via painter (`src/icons.rs`), sem fonte de ícone nem asset pesado.
- Tipografia: fonte padrão do egui (proporcional), corpo 15 px, headings 20–27 px.
