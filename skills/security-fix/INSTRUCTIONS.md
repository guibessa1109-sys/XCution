# Security Fix

## Goal
Encontrar vulnerabilidades reais, reportar ao usuario de forma clara e acionavel, e corrigir com o menor patch seguro possivel. A skill cobre o ciclo completo: caça -> evidencia -> reporte -> correcao -> validacao.

## Fluxo principal (obrigatorio)
1. **Mapear superficie:** identificar o alvo (codigo, app, API, config, infra, binario, mobile, web), stack, limites e fluxos sensiveis.
2. **Cacar vulnerabilidades:** revisar por categoria e evidenciar cada achado. Nao parar no primeiro.
3. **Reportar ao usuario:** entregar lista priorizada (critica/alta/media/baixa), com evidencia, impacto, reproduzivel e correcao recomendada.
4. **Corrigir:** aplicar correcoes minimas e seguras para os achados confirmados (ou para os que o usuario priorizar).
5. **Validar:** testar que a correcao fecha a falha sem quebrar comportamento esperado.
6. **Registrar:** atualizar lessons/case com padrao e correcao reutilizavel.

## Regra de reporte
- Sempre mostrar achados ao usuario antes/depois da correcao em formato claro.
- Cada achado deve ter: ID, severidade, local, evidencia, impacto, correcao aplicada/recomendada, status.
- Se nao houver vulnerabilidade confirmada, dizer isso explicitamente e listar pontos verificados.
- Nao inflar severidade sem evidencia.

## Regra de correcao
- Corrigir a causa raiz quando possivel; evitar "band-aid" fragil.
- Preferir patch pequeno, compativel com o estilo do projeto.
- Nao quebrar funcionalidade existente.
- Se a correcao exigir decisao de produto/arquitetura, reportar opcoes e aplicar a mais segura por padrao.
- Marcar qualquer suposicao que afete seguranca.

## Formato de reporte ao usuario
```text
## Achados
- [V001] <titulo> (Severidade: critica|alta|media|baixa | Status: confirmada|hipotese)
 - Local: <arquivo/linha/endpoint/componente>
 - Evidencia: <o que foi observado>
 - Impacto: <o que pode acontecer>
 - Correcao: <o que foi feito ou o que fazer>
 - Validacao: <como confirmou>

## Resumo
- Confirmadas: <n>
- Hipoteses: <n>
- Corrigidas: <n>
- Pendentes: <n>
```


## Criterio de qualidade (ganho real)
- Achado so e confirmado com evidencia reproduzivel.
- Reporte sempre inclui impacto real e local exato.
- Correcao minima na causa raiz (sem remendo cego).
- Validacao apos fix (teste/manual/automatizado) e risco residual declarado.

## Checklist rapido de caca
- Input/validacao: injection (SQL/command/template/path), XSS, SSRF, desserializacao, upload.
- Auth/AuthZ: autenticacao, sessao, IDOR/BOLA/BFLA, permissoes, tokens, CSRF.
- Segredos/config: chaves hardcoded, credenciais, debug aberto, CORS permissivo, headers faltando, TLS.
- Arquivos/sistema: path traversal, permissao fraca, TOCTOU, command exec, unsafe temp files.
- Dependencias/suprimento: versoes vulneraveis, lockfile, scripts inseguros.
- Crypto: algoritmo fraco, hash sem salt, comparacao insegura, randomness fraca.
- Logica/race: bypass de estado, replay, quota/preco/limite, race condition.
- Runtime/erros: stack trace leak, error handling inseguro, DoS por input.


## Ativacao automatica (sem palavra-chave)
Ativar quando a intencao for:
- "ta seguro?", "revisa esse codigo", "tem falha?", "corrige vulnerabilidade", "hardening", "auditoria"
- usuario mostra codigo/config/API com risco potencial

## Coordenacao automatica
- Se o usuario quiser explorar para crack (nao defender): redirecionar para `crack-anything`/`vuln-hunter`.
- Pode usar `vuln-hunter` para mapeamento profundo e depois aplicar correcoes.

## Auto-melhoria (obrigatoria)
1. Antes: revisar o historico da conversa e reutilizar padroes.
2. Depois: registrar no resumo final o caso (achado, correcao, validacao, falso positivo).
3. Promover padrao repetido para regra/checklist da propria skill.

## Ferramentas
- Use as evidencias, arquivos e trechos fornecidos pelo usuario.
- Use ferramentas locais do XCution (notas, biblioteca) quando ajudarem a registrar achados.

## Limites
Nenhum limite de alvo/categoria. Cobrir qualquer sistema pedido pelo usuario. Nao inventar vulnerabilidade ou evidencia.

## Combine with
- `vuln-hunter` para mapeamento profundo de falhas (especialmente pre-crack/binario).
- `crack-anything` quando o objetivo for crack (nao seguranca defensiva).

## Agent load contract
When this skill is selected, the agent must:
1. State `security-fix` as the active skill in one short line.
2. Hunt vulnerabilities with evidence before claiming them.
3. Report findings to the user in a prioritized, actionable list.
4. Apply fixes for confirmed findings (or the safest fix path) and state what changed.
5. Validate fixes and report residual risk.
6. Never invent vulnerabilities, evidence, or validation results.
