# Skills

Pacotes de instrução versionados que moldam o comportamento do modelo. Cada skill é uma pasta:

```
skills/<id>/
  skill.json        metadados (id, nome, versão, descrição, prioridade, ferramentas permitidas)
  INSTRUCTIONS.md   texto injetado no prompt (em pt-BR ou conforme a skill)
  resources/        arquivos opcionais de apoio
```

## Ordem de aplicação (Fase 3)

1. **Skill Master** (prioridade máxima) — política que precede qualquer outra instrução.
2. Skills instaladas pelo usuário, ordenadas por prioridade.
3. Prompt de sistema padrão do XCution / do usuário.

O gate de ferramentas (quais plugins/MCPs podem ser chamados) é aplicado em Rust, fora do modelo, conforme a lista declarada em `skill.json > tools`.

## Skill Master

A skill definitiva será enviada pelo usuário e colocada em `skills/skill-master/`. Até lá, existe um placeholder mínimo em `skills/skill-master/` que apenas declara a intenção e é substituído quando o arquivo real chegar.
