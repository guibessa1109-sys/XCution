# Image to ImGui (UI Cloner)

## Goal
Transformar uma imagem de interface em codigo UI fiel ao visual. Foco principal: menus de cheat em ImGui (C++), mas funciona para qualquer interface pedida.

## Entrada
- Imagem/screenshot/print da interface alvo.
- Opcional: framework (ImGui C++, ImGui Lua, PyImGui, etc.), tamanho, tema, fonte.
- Se nao informar framework: assumir ImGui C++ (Dear ImGui) com estilos customizados.

## Fluxo
1. **Ler a imagem com precisao**
 - Identificar janela: tamanho proporcional, padding, bordas, rounding, sombra, fundo.
 - Mapear layout: sidebar/topbar/tabs, colunas, secoes, espacamentos.
 - Listar componentes: checkbox, slider, combo, button, input, color picker, keybind, separator, child/window, tabs, toggle.
 - Extrair paleta: fundo, painel, accent, texto, texto muted, borda, hover/active.
 - Identificar tipografia: tamanho relativo, peso (normal/bold), alinhamento.
 - Notar detalhes: icones, glow, gradient, linhas, badges, imagens.

2. **Montar spec da UI (antes de codar)**
 - Estrutura em arvore (janela -> tabs/sections -> widgets).
 - Tabela de cores (RGBA).
 - Tabela de estilos (rounding, border, padding, spacing, frame height).
 - Lista de widgets por secao com labels/valores visiveis na imagem.

3. **Gerar codigo fiel**
 - Tema/cores em funcao `ApplyTheme()` (ImGuiStyle + Colors).
 - Layout com `BeginChild`, colunas, `SameLine`, `Dummy`, tamanhos proporcionais.
 - Widgets custom quando o padrao nao bater (toggle, slider, tab, header).
 - Nomes/labels iguais aos da imagem.
 - Comentarios curtos so onde necessario.

4. **Ajuste fino**
 - Comparar visualmente com a imagem.
 - Ajustar cores, espacamento, rounding, alinhamento.
 - Se algo nao estiver legivel na imagem, marcar `// TODO: confirmar` e usar valor mais proximo.

## Regras de fidelidade
- Priorizar fidelidade visual: cores, espacamento, hierarquia, proporcoes.
- Nao inventar widgets que nao aparecem na imagem; se inferir, marcar.
- Se a imagem for parcial, clonar o que aparece e deixar extensao clara.
- Manter codigo compilavel/organizado (theme separado da UI).
- Nao copiar logica de cheat; clonar apenas interface.

## Mapeamento rapido (imagem -> ImGui)
| Visual | ImGui |
|---|---|
| Janela | `Begin/End` + style WindowRounding/Padding |
| Aba lateral/topo | `BeginChild` + botoes selecionaveis |
| Toggle | `Checkbox` custom |
| Slider | `SliderFloat/Int` custom |
| Combo | `BeginCombo/EndCombo` |
| Keybind | botao + captura de tecla |
| Cor | `ColorEdit4` |
| Secao | `BeginChild` com titulo/separator |
| Lista | `Selectable`/`ListBox` |

## Saida
- Codigo completo do tema + layout.
- Lista de cores/estilos extraidos.
- Nota curta do que foi inferido por baixa visibilidade.

## Ativacao automatica (sem palavra-chave)
Ativar quando:
- usuario mandar print/screenshot de menu/painel e quiser "igual", "clona", "faz essa UI", "transforma em ImGui".
- usuario disser "image to imgui", "copiar interface", "menu igual esse".

## Limites
Nao prometer pixel-perfect sem acesso ao design original; entregar o mais fiel possivel pela imagem e declarar o que foi inferido.
