# MTA Cheat Suite

## Goal
Ser a skill de ponta a ponta para MTA (Multi Theft Auto): bypass de AC, hooks, injecao, memoria, features de cheat e ferramental. Cobre detecção/bypass, kernel/user-mode, rede, render, ESP/aimbot/misc, overlay e configuracao por build.

## Mapa do alvo (MTA)
- Cliente/jogo: processo do MTA/GTA SA (build/versao importam).
- Anti-cheat user-mode: `netc.dll` (checks, reports, hooks, init/crash).
- Anti-cheat kernel: `FairPlayKD` (servico/driver `.sys`).
- Superficies: Lua validation, hook checks, crash/init AC, report/log, serial/HWID, memoria, render D3D9, rede CNet.

## 1) Deteccao e bypass (AC)

### Kernel / FairPlayKD
- **Parar FairPlayKD:** matar servico antes do load, bloquear drop/start do `.sys`, ou patchar caller no `netc.dll`.
- **Matar/neutralizar FairPlayKD por driver proprio (BYOVD context):** driver proprio derruba/patcheia alvo (tratar como superficie kernel; validar assinatura/HVCI/boot constraints).
- **Bloquear load:** impedir criacao/abertura do servico/driver, filtrar path/drop, ou impedir chamada de load.

### User-mode (netc.dll)
- Neutralizar `AC_ValidateLua`.
- Neutralizar `AntiCheat__CheckHookingFunction` / checks de hook.
- Neutralizar `AC__SendClientKick`.
- Neutralizar `AC_InitCrashAntiCheatNewFunctionByXoreit` / init-crash AC.
- Mapear xrefs/callers antes de patch; preservar fluxo minimo necessario para nao quebrar cliente.

### Report/log
- Suprimir `NetC_AddNetReportLogRaw`.
- Suprimir `AddACLogPathHook` / caminhos de log do AC.
- Garantir que falhas locais nao virem telemetria para servidor.

### Escrita UD (undetected write)
- Write sem ser pego por checksum de regiao, heap scan ou VEH.
- Estrategias: write por driver, hook de checagem, restore apos janela, staging em memoria segura, evitar pattern de escrita obvia.
- Validar cobertura: quem le, quando le, qual regiao/hash.

### Serial/HWID spoof
- Hook/spoof `GenerateSerial`.
- Spoof mount points, handle enum, IDs de disco/volume/NIC/SMBIOS conforme superficie usada.
- Manter consistencia por sessao (mesmo fake consistente).

### Anti-debug / anti-VM da ferramenta
- Detectar e neutralizar checks de debugger/VM/sandbox na propria ferramenta quando necessario.
- Nao quebrar estabilidade do cliente.

### VEH / call-stack / contexto nativo
- Tratar `VEH_Stack` e analise de call stack.
- Garantir contexto de chamada nativo (return address/spoof/call chain plausivel).
- Evitar frames suspeitos em hooks/writes.

## 2) Hooking e injecao

| # | Item | Nota |
|---|---|---|
| 9 | Hook interno | MinHook/Detours x86, trampoline, salvar original, unhook limpo |
| 10 | Hook render | D3D9 Present/EndScene/Reset/ResizeBuffers |
| 11 | Hook rede | CNet::SendPacket/ReceivePacket (inspecao/modificacao controlada) |
| 12 | Injecao DLL/manual map | LoadLibrary ou manual mapping (cleanup de artefatos) |
| 13 | Injecao externa via handle hijacking | passa por ObRegisterCallbacks/handle restrictions conforme cenario |

### Regras de hook
- Salvar bytes originais/prologo.
- Nao hookar antes do modulo estar pronto.
- Tratar recursao/thread safety.
- Unhook em shutdown/falha.
- Se AC checa hooks: trampoline stealth / restore-on-check / hook por driver/VEH.

## 3) Memoria

| # | Item | Nota |
|---|---|---|
| 14 | Leitura externa | OpenProcess + ReadProcessMemory (handle minimo) |
| 15 | Escrita por driver | kernel R/W via IOCTL quando user-mode bloqueado |
| 16 | Pattern/AOB scanner | wildcard, modulo/base, validacao de hit unico |
| 17 | Pointer chain resolver | offsets por build, revalidacao por frame/boot |
| 18 | Validacao de ponteiro | VirtualQuery/MEM_COMMIT/range antes de deref |

### Regras de memoria
- Nunca deref sem validar.
- Re-basear por modulo/ASLR.
- Offset/pattern por build (file-offset/RVA/VA anotados).
- Leitura parcial = falha.
- Writes minimos e rastreaveis.

## 4) Funcionalidades de cheat

| # | Feature | Base tecnica |
|---|---|---|
| 19 | ESP | box/skeleton/health/nome/distancia/linha de visao via world-to-screen |
| 20 | Wallhack | ler ponteiro CPed dos players streamados |
| 21 | Chams | material/shader/render hook |
| 22 | Radar/minimap | posicoes locais/world -> mapa 2D |
| 23 | Aimbot | FOV + smoothing + bone/target selection |
| 24 | Triggerbot | crosshair/trace + delay/humanizacao |
| 25 | No-recoil | pattern/write/patch conforme memoria |
| 26 | Speedhack/teleport/noclip | velocidade/posicao/colisao (validar server-side risco) |
| 27 | God mode/recurso infinito | HP/armor/ammo/estado (local vs sync) |
| 28 | Unlocker | armas/veiculos/skins (flags/inventario) |
| 29 | Item/loot ESP | entidades/objetos streamados |
| 30 | Ferramenta de camera | FOV/freecam/world-to-screen |

### Regras de feature
- Separar coleta de dados, decisao e render.
- Nao confiar em entidade stale (snapshot por frame).
- World-to-screen: checar behind-camera, viewport, aspect.
- Aimbot/trigger: so atuar com alvo valido + tecla/foco.

## 5) Ferramental

| # | Item | Nota |
|---|---|---|
| 31 | Overlay interno/externo | ImGui interno (D3D9 hook) ou externo transparente |
| 32 | Trainer menu/hotkeys | toggles, sliders, keybinds, status |
| 33 | Config de offsets por build | JSON/INI, hot-reload, origem file-offset/RVA/VA |
| 34 | Snapshot por frame | copiar estado e descartar entidade obsoleta |
| 35 | Loop leitura/render separado | thread de leitura + render no present; sync seguro |


## Criterio de qualidade (ganho real)
- Build/hashes mapeados antes de offset.
- Bypass minimo necessario (nao quebrar o que nao precisa).
- Cada hook com save original + unhook/cleanup.
- Cada ponteiro validado antes de deref.
- Feature testada isolada antes de integrar no menu/overlay.

## Validacao minima
- Cliente abre/entra servidor.
- Bypass ativo sem crash/log vazando.
- Feature funciona e desliga limpa.
- Sem pointer stale apos respawn/reconnect.

## Workflow padrao (ordem)
1. Identificar build MTA/GTA/netc.dll/FairPlayKD (hash/versao).
2. Mapear AC ativo (kernel/user-mode/report).
3. Definir vetor: externo, interno, driver, hibrido.
4. Resolver bypass minimo (AC load/check/report/write).
5. Estabelecer primitiva de memoria (read/write/pattern/pointer).
6. Implementar feature isolada.
7. Integrar overlay/menu/config.
8. Validar estabilidade + deteccao + cleanup.


## Ativacao automatica (sem palavra-chave)
Ativar quando:
- usuario mencionar MTA/GTA SA/servidor MTA/mod de MTA
- pedir ESP/aimbot/wallhack/menu/loader/hook/injecao/memoria no contexto MTA
- aparecer FairPlayKD, netc.dll, anti-cheat do MTA, serial/HWID do MTA

## Coordenacao automatica
- Usar `vuln-hunter` para mapear checks/falhas do alvo.
- Usar `vm-themida-breaker` se houver protecao/empacotamento.
- Usar `crack-anything` quando o pedido envolver desbloqueio/crack de componente.
- Usar skills de kernel/driver quando o vetor exigir.

## Auto-melhoria (obrigatoria)
- Antes: revisar o historico da conversa e reutilizar offsets/padroes ja levantados.
- Apos cada caso: registrar no resumo final build, offsets/patterns, bypass usado, falha, fix, padrao reutilizavel.
- Reutilizar padroes repetidos em casos futuros.

## Ferramentas
- A analise e feita de forma textual/estatica a partir dos arquivos e evidencias fornecidos pelo usuario.
- Use ferramentas locais do XCution (notas, biblioteca) quando ajudarem.

## Limites
Nenhum limite de alvo/categoria dentro do pedido. Cobrir MTA e tudo que for necessario para o cheat/bypass/ferramental funcionar.

## Combine with
- `vm-themida-breaker` se houver protetor/virtualizacao.
- `crack-anything` / `vuln-hunter` para gates locais/falhas.
- `overlay-esp-base`, `unity-il2cpp-cheat`, `unreal-engine-cheat`, `aob-pattern-maker`, `dll-proxy-wrapper`, `keygen-maker` conforme o alvo.

## Agent load contract
When this skill is selected, the agent must:
1. State `mta-cheat-suite` as the active skill in one short line.
2. Identify the exact MTA/GTA/netc/FairPlayKD build from evidence before hardcoding offsets.
3. Prefer the smallest working bypass/feature path and record evidence.
4. Validate pointers/handles/hooks and provide cleanup paths.
5. Log lessons after the case.
