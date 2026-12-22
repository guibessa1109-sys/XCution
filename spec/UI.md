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
- `MODELO E MOTOR`: modelo selecionado, precisão do KV (ciclo auto→q8→q4→f16), threads (0 = automático).
- `AMOSTRAGEM`: temperatura, top_p, top_k, repeat_penalty, máx. tokens (0 = até o fim do contexto nativo).
- `POLÍTICA E FERRAMENTAS`: Skill Master (toggle), Skills instaladas, ferramentas locais (toggle), Plugins & MCP.
- `DADOS E PRIVACIDADE`: conversas (local), exportar (JSON/MD), limpar tudo, caminho dos dados.
- `SOBRE`: versão, privacidade, licença, estado do motor.

### 4. Modelos
- Card do aparelho: tier, arquitetura, núcleos, RAM total/disponível, barra de armazenamento, aviso de contexto nativo.
- Busca por nome/família + botão de re-probe.
- Seção `DOWNLOADS` com barra de progresso, velocidade, cancelar/limpar.
- Lista agrupada por família. Cada card mostra: nome, vendor/parâmetros/ativos/quantização/tamanho, linha de contexto (com dados do GGUF real quando baixado: `ctx nativo (GGUF)`, summary, pegada q8/q4) e badge de status (`RODA`, `APERTADO`, `NÃO CABE AQUI`, `REQUER PC`).
- Ações por modelo: Baixar (ou progresso), Carregar/Descarregar, Selecionar, Excluir, Tentar de novo.
- Modelos não habilitados ficam visíveis em cinza; o motivo aparece no card.
- Selecionado: fundo `accent_dim` + borda `accent`.

### 4b. Telas de extensão (v0.4)
- **Biblioteca**: busca full-text, CRUD de notas, lista de arquivos indexados.
- **Plugins & MCP**: lista de ferramentas nativas com status da política (permitida/bloqueada), toggle de ferramentas, servidor MCP (toggle, porta, status, endpoint).
- **Imagens**: tela informativa (geração de imagem fora do escopo atual).
- **Personalizar**: presets de acento, tamanho de fonte, modo compacto, prompt de sistema adicional.
- **Skills**: lista com prioridade/origem/status, ativar/desativar, editar, excluir, formulário de instalação/substituição.
- **Skill Master**: descrição da camada, toggle, instalação da versão definitiva.

## Identidade
- Logo: "X" em dois traços crimson (um escuro→claro), losango externo translúcido, anel central. Desenhado via painter na UI e gerado em PNG/SVG em `branding/`.
- Ícones: todos desenhados via painter (`src/icons.rs`), sem fonte de ícone nem asset pesado.
- Tipografia: fonte padrão do egui (proporcional), corpo 15 px, headings 20–27 px.
