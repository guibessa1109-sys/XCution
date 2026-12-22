# Anti-Debug/Anti-Dump/Unpack Pack

## Fluxo
1. Identificar protecoes: IsDebuggerPresent, NtQueryInformationProcess, timing, VEH, TLS, packer.
2. Neutralizar checks minimos (patch/hook/plugin/debugger config).
3. Achar OEP/codigo real.
4. Dump memoria.
5. Rebuild IAT/imports (Scylla/ImportREC equivalente).
6. Fixar PE e validar execucao.

## Ferramentas
- x64dbg + Scylla, HxD, DIE, PE-bear/CFF Explorer.

## Criterio de pronto
- Dump executa, imports resolvidos, analise estatica possivel no binario real.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
