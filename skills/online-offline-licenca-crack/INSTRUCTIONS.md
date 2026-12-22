# Crack de Licenca Online/Offline

## Quando ativar
- "trial expirou", "serial invalido", "licenca invalida", "login obrigatorio"
- ativacao online/offline, HWID, assinatura, token, DRM, servidor
- app pede conta/assinatura pra liberar feature

## Regra de ouro
- **Separar o que e local e o que e remoto.**
- Se o servidor decide entitlement real, atacar o boundary do cliente (check local, resposta, token, cache, fallback offline) com evidencia.
- Se for local, quebrar no gate real (nao no sintoma).

## Playbook
### Offline/local
1. Achar string/erro -> xref -> funcao de decisao.
2. Identificar tipo: serial, HWID, trial time, feature flag, assinatura.
3. Rota: patch/branch invert/keygen/forged response/hook retorno.
4. Cobrir checks redundantes (startup/timer/save/export/restart).

### Online/misto
1. Mapear endpoints/domains/API calls/imports de rede.
2. Capturar request/response (proxy/frida/hook WinHTTP/WinINet/socket).
3. Descobrir o que o cliente confia (bool, token, assinatura, payload).
4. Rotas possiveis:
   - hook no validador local (retorno true/estado licenciado)
   - forged response/replay local
   - proxy local para resposta esperada
   - patch do parser/verificador de assinatura (quando aplicavel)
   - fallback offline forçado (se existir)

## Checklist de evidencia
- Ponto de decisao (RVA/offset/funcao)
- Input/Output do gate
- Se existe check remoto real
- Se patch afeta integridade
- Teste em copia limpa

## Anti-travamento
- Nao capturar trafego infinito; filtrar host/processo alvo.
- Nao rodar debugger + tracer pesado + build ao mesmo tempo sem necessidade.
