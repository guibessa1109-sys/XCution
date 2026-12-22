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

Embutida como **placeholder** (`skills/skill-master/`, `placeholder: true`):
regras mínimas de local-first/honestidade/segurança. Quando o usuário enviar a
Skill Master definitiva, basta instalá-la com id `skill-master` (tela Skills →
Instalar skill, ou Tela Skill Master → "Instalar Skill Master definitiva…");
o app substitui o placeholder automaticamente. A Skill Master pode ser
desativada nas configurações (toggle), mas nunca é apagada.