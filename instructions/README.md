# Instructions

Prompts de sistema e políticas do XCution, versionados em markdown simples.

## Ordem de montagem do prompt (Fase 3)

```
[1] skills/skill-master/INSTRUCTIONS.md   (política de prioridade máxima — enviada pelo usuário)
[2] instructions/system.md                (persona/regras padrão do XCution)
[3] prompt personalizado do usuário       (Configurações → Personalizar)
[4] histórico da conversa
[5] mensagem atual (+ contexto de ferramentas conforme o gate)
```

Trocar o texto da Skill Master é editar `skills/skill-master/INSTRUCTIONS.md` e reinstalar/recompilar o pacote — sem tocar no código do app.
