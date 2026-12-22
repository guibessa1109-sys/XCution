# Vuln Hunter (Failure Map para Crack)

## Goal
Ser o cerebro de mapeamento da skill `crack-anything`. Antes de crackear, esta skill encontra e lista TODAS as falhas, vulnerabilidades, gates, checks e barreiras do alvo para que o crack seja planejado e executado no ponto certo.

Exemplo de fluxo:
- Pedido: "crackeia esse programa"
- `vuln-hunter`: mapeia todas as falhas/gates/checks/vulnerabilidades e entrega o mapa completo
- `crack-anything`: usa o mapa para escolher rota, aplicar crack, validar e registrar

## O que conta como "falha" (cobrir tudo)
- Gates de licenca: serial, assinatura, keyfile, conta, HWID, maquina, data/expiracao, trial, feature flag.
- Gates de login/ativacao: autenticacao local/remota, token, sessao, entitlement, callback de servidor.
- Protecoes e barreiras: integridade, checksum, assinatura de codigo, anti-debug, anti-tamper, anti-dump, VM/obfuscacao, packer, root/jailbreak/env checks.
- Falhas de implementacao: comparacao fraca, branch invertivel, validacao local confiavel, crypto misuse, segredo hardcoded, verificador spoofavel, caminho de arquivo previsivel, DLL search order, permissoes fracas.
- Falhas de protocolo/logica: replay, bypass de estado, parametro confiavel no cliente, resposta spoofavel, downgrade, offline fallback inseguro.
- Falhas de memoria/runtime: overflow, OOB, UAF, format string, injection, hook point, patch point, exposed exports, script/JS desprotegido.
- UI/fluxo: nag, popup, timer, bloqueio de feature, watermark, limite de uso, export bloqueado, save bloqueado.
- Qualquer outra barreira que impeca uso, ativacao, feature ou execucao correta do alvo.


## Ativacao automatica (sem palavra-chave)
Ativar quando a intencao for:
- descobrir o que esta bloqueando ("por que nao abre", "onde valida licenca", "qual check falha")
- achar falhas/vulnerabilidades/pontos de entrada em binario/app/web/jogo
- preparar terreno para crack (sempre antes do crack)

## Coordenacao automatica
- Se o objetivo final for crack/desbloqueio: entregar handoff para `crack-anything`.
- Se houver protecao pesada (VMProtect/Themida/packer): acionar `vm-themida-breaker`.
- Se for MTA: acionar `mta-cheat-suite`.
- Se for defesa/correcao de seguranca: acionar `security-fix`.

## Como a IA deve usar esta skill
1. **Definir alvo e objetivo do crack:** nome, versao/build, tipo, o que precisa destravar/funcionar.
2. **Coletar evidencia base:** hash/size, arquivos, imports/exports, strings, configs, endpoints, processos, registry, protocolo, certificados, recursos.
3. **Mapear superficie completa:** entradas, parsing, auth, licenca, update, rede, IPC, arquivos, plugins, scripts, loaders, drivers, features bloqueadas.
4. **Enumerar TODAS as falhas/gates:** varrer por categoria e listar cada ponto de falha/barreira com evidencia. Nao parar no primeiro.
5. **Localizar decisao tecnica:** para cada item, registrar onde ocorre (funcao, RVA/VA/fileoff, string xref, script, endpoint, classe, recurso, regkey, arquivo).
6. **Avaliar explorabilidade para crack:** dizer se e local/remoto, contornavel por patch/hook/proxy/repack/keygen/forged input/protocolo, risco de integridade e dependencia de servidor.
7. **Priorizar para o crack:** ordenar por caminho mais curto/estavel que destrava o objetivo real.
8. **Entregar mapa para crack-anything:** lista completa + recomendacao de rota por item + ordem sugerida de execucao.


## Criterio de confirmacao (ganho real)
- **Confirmada:** evidencia + local + reproducao minima.
- **Hipotese:** sinal forte, sem reproducao completa.
- **Descartada:** teste mostrou falso positivo (registrar por que).

## Saida minima obrigatoria
- Mapa F001..F00N com: tipo, local, evidencia, gatilho, impacto, contornavel, rota sugerida.
- Cobertura: o que foi analisado e o que faltou.
- Ordem recomendada para crack (menor risco/maior efeito primeiro).

## Mapa de falhas (formato obrigatorio)
```text
alvo: <nome> <versao/build> <sha256/contexto>
objetivo_do_crack: <o que destravar>
superficie: <arquivos/modulos/endpoints/fluxos>
cobertura: <o que foi analisado + o que nao foi>
falhas:
 - id: F001
    tipo: <licenca|trial|login|integridade|anti-debug|protocolo|logica|memoria|ui|outro>
    severidade_para_crack: <alta|media|baixa>
    local: <fileoff/VA/RVA/funcao/script/endpoint/regkey/arquivo>
    evidencia: <strings/xrefs/bytes/comportamento/trace>
    gatilho: <acao que dispara>
    impacto: <o que bloqueia>
    contornavel: <sim|parcial|nao|depende-servidor>
    rota_sugerida: <patch|hook|proxy|repack|keygen|forged-input|protocolo|patch-data|outro>
    notas: <pre-condicoes/riscos/integridade>
ordem_recomendada: <F00x -> F00y -> ...>
handoff_para_crack_anything: <resumo do melhor caminho>
```

## Regras de exaustao
- Nao parar no primeiro gate. Continuar ate cobrir todas as categorias relevantes.
- Se houver varias features bloqueadas, listar cada gate separado.
- Se houver checagens redundantes (startup + timer + save + export), listar todas.
- Marcar cobertura: "completo no escopo analisado" ou "parcial" com o que faltou.
- Item sem prova e hipotese; item com prova vira falha confirmada.
- "Todas as falhas" significa todas as falhas encontradas na evidencia disponivel, com cobertura explicita.

## Auto-melhoria (obrigatoria a cada alvo)
1. **Antes:** revisar o historico da conversa e reutilizar padroes/checks que ja deram resultado.
2. **Durante:** anotar hipoteses, sinais, falsos positivos e pontos cegos.
3. **Depois (achou ou nao):** registrar no resumo final a entrada factual:
 - data, alvo, versao/hash
 - superficie mapeada
 - falhas confirmadas/hipoteses
 - onde estava a decisao
 - rota de crack recomendada/que funcionou
 - falso positivo/armadilha
 - padrao reutilizavel
 - proximo atalho para alvo parecido
4. **Promocao:** padrao repetido em 2+ casos sobe para regra/checklist da propria skill.
5. **Qualidade:** so marcar falha como confirmada com evidencia; sem evidencia fica hipotese.

## Integracao com crack-anything
- Esta skill e o passo 1 do crack: mapear falhas.
- `crack-anything` e o passo 2: escolher rota e executar.
- O handoff minimo para `crack-anything` deve conter: alvo/hash, lista completa de falhas, pontos de decisao, cobertura de integridade e ordem recomendada.
- Se `crack-anything` estiver ativa, esta skill nao substitui o crack; ela prepara o crack.

## Limites
Nenhum limite de alvo ou categoria. A skill cobre mapeamento de falhas e vulnerabilidades em programas, jogos, launchers, DLLs, mobile, web, servicos, drivers e qualquer alvo pedido.

## Combine with
- `crack-anything` para execucao da rota de crack.
- `vm-themida-breaker` para protecoes pesadas.
- `security-fix` para auditoria defensiva.
- `mta-cheat-suite`, `apk-android-crack`, `electron-asar-crack`, `online-offline-licenca-crack` conforme o alvo.

## Agent load contract
When this skill is selected, the agent must:
1. State `vuln-hunter` as the active skill in one short line.
2. Map the full attack/crack surface before proposing a crack route.
3. Enumerate all relevant failure points/gates found, not just the first one.
4. Label each item as confirmed or hypothesis with evidence and coverage.
5. Provide a structured failure map with locations and recommended crack routes.
6. Hand off the map to `crack-anything` logic (or continue into crack only when requested).
7. Never invent evidence; separate observation from inference.
8. Record the case and append lessons after each target.
