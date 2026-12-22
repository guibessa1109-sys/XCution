# Instructions

Prompts de sistema e políticas do XCution, versionados em markdown simples.

## Ordem de montagem do prompt (implementada em `src/skills.rs`)

```
[1] Identidade base do XCution        (local-first, honestidade, sem rede — embutida)
[2] Skills ativas por prioridade      (Skill Master primeiro; texto de INSTRUCTIONS.md de cada uma)
[3] Prompt adicional do usuário       (tela Personalizar → settings.system_prompt)
[4] Documentação das ferramentas      (somente as permitidas pela política + formato <tool_call>)
[5] histórico da conversa + mensagem atual (via chat template do GGUF no llama.cpp)
```

`instructions/system.md` neste diretório é a referência legível da identidade
base (o texto efetivo está embutido no binário em `src/skills.rs`).

## Trocar a Skill Master

Instale a skill definitiva com id `skill-master` (tela Skills → Instalar skill,
ou Tela Skill Master → "Instalar Skill Master definitiva…"). Ela substitui o
placeholder embutido automaticamente — sem recompilar o app. Enquanto o
placeholder estiver ativo, valem as regras mínimas de `skills/skill-master/INSTRUCTIONS.md`.