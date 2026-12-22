# Crack Orchestrator (Mini-Agentes)

## Quando ativar
- Pedido de crack/bypass/desbloqueio/ativacao/clone.
- Alvo protegido (VMProtect/Themida/Denuvo/packers/anti-debug).
- Caso dificil que precisa dividir trabalho.

## Regra de ouro
- **Nao sair crackeando no escuro.** Primeiro mapear superficie e gates.
- **Mini-agentes em paralelo logico**, mas com limite de performance (sem travar a maquina).
- **Cada mini-agente entrega artefato curto e objetivo**.

## Mini-agentes (papéis)
1. **Recon**
   - Hash, tipo, arch, imports, strings, sections, entropy, sinais de rede/licenca.
2. **VulnHunter**
   - Lista F001..N de gates/falhas/checks (local/remoto, impacto, rota sugerida).
3. **RE-Trace**
   - xrefs + fluxo de decisao real (branch/retorno/API). Confirma gate.
4. **Unpack-VM** (somente se protegido)
   - Boundary/OEP/IAT/dump. Nunca patchar bytecode VM; atacar retorno/host.
5. **Proto-Spy** (somente se online)
   - Diferenca cliente vs servidor, tokens/assinaturas, replay/forged response local.
6. **Bypass-Builder**
   - Implementa menor rota que funciona (patch/hook/proxy/keygen/repack).
7. **Validator**
   - Testa copia limpa, restart, persistencia, feature real.

## Politica de performance (anti-travamento)
- Perfil default: `balanceado`.
- Scan parcial controlado (nao carregar arquivo inteiro em RAM quando gigante).
- Hash em stream (arquivo inteiro) separado de scan.
- Evitar rodar multiplas ferramentas pesadas ao mesmo tempo.
- Trace/debug curto e por objetivo (sem loop infinito).
- Se alvo grande/protegido: dividir em rodadas.

## Fluxo
1. Definir objetivo + coletar contexto minimo.
2. Rodar Recon e consultar o historico da conversa por protecao/erro.
3. Rodar VulnHunter (mapa completo).
4. Rodar RE-Trace/Unpack-VM/Proto-Spy conforme evidencias.
5. Bypass-Builder aplica rota minima.
6. Validator prova funcionamento.
7. Registrar no resumo final o que funcionou/falhou.

## Saida obrigatoria
- Tabela/lista curta de mini-agentes e status.
- Mapa de falhas (ou referencia ao mapa).
- Rota escolhida + justificativa.
- Risco (integridade/remoto/versao).
- Proximo passo objetivo.
