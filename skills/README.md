# Skills

Pacotes de instrução versionados que moldam o comportamento do modelo. Cada skill é uma pasta:

```
skills/<id>/
  skill.json        metadados (id, nome, versão, descrição, prioridade, tools_allow)
  INSTRUCTIONS.md   texto injetado no prompt (pt-BR)
```

No aparelho, as skills do usuário ficam em `data_dir/skills/<id>/` e **substituem**
a skill embutida de mesmo id. A UI (tela Skills) instala/edita/remove skills sem
precisar de rebuild.

## skill.json

```json
{
  "id": "minha-skill",
  "name": "Minha Skill",
  "version": "1.0.0",
  "description": "opcional",
  "priority": 100,
  "always_apply": false,
  "tools_allow": null,
  "instructions": "INSTRUCTIONS.md",
  "placeholder": false
}
```

Semântica de `tools_allow` (gate em Rust, não só prompt):

| Valor | Efeito |
|---|---|
| ausente / `null` | todas as ferramentas permitidas |
| `[]` | nenhuma ferramenta |
| `["calculadora", "notas"]` | somente as listadas |

A política efetiva é a **interseção** das `tools_allow` das skills ativas (mais
`tools_enabled` nas configurações). `tools::execute` recusa qualquer ferramenta
fora da política antes de executar.

## Ordem de aplicação no prompt

1. Identidade base do XCution (local-first, honestidade).
2. **Camada de política**: skills ativas em ordem de prioridade (desc).
   A **Skill Master** (id `skill-master`, prioridade 1000) vem primeiro e
   "vence em conflito" — declarada como governança de prioridade máxima.
3. Prompt de sistema adicional do usuário (tela Personalizar).
4. Documentação das ferramentas permitidas + formato `<tool_call>`.

## Skill Master

Embutida como **placeholder** (`skills/skill-master/`): regras mínimas de
local-first/honestidade/segurança. O app marca essa instância em memória
como `placeholder: true` automaticamente enquanto nenhuma definitiva foi
instalada — isso é decidido em `SkillBook::reload()`, não lido do
`skill.json` em disco.

Quando o usuário tiver a Skill Master definitiva, instala pelo bloco
dedicado **"Skill Master definitiva"** na tela Skills (ou pelo botão
"Instalar Skill Master definitiva…" no diálogo informativo da Skill Master);
o app substitui o placeholder automaticamente. **Não** dá pra instalá-la pelo
formulário genérico "Instalar skill" — esse formulário recusa de propósito o
id `skill-master`, porque a prioridade/`always_apply` dela nunca podem vir de
um campo escolhido livremente pelo chamador.

A Skill Master **não pode ser desativada** nas configurações — fica sempre
ativa (`active_skills()` a inclui incondicionalmente) e nunca é apagada
(`uninstall()` recusa o id `skill-master`). O que o usuário controla é só o
*conteúdo* dela (instalando a sua definitiva por cima do placeholder); a
governança (prioridade máxima, sempre aplicada) é forçada pelo código em
todo carregamento, independente do que estiver gravado no `skill.json`.