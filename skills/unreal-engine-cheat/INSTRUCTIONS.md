# Unreal Engine UE4/UE5 - Cheat/SDK/ESP

## Fluxo
1. Identificar versao UE/build (strings, imports, metadata).
2. Achar bases: GWorld, GObjects/GUObjectArray, GNames/FNamePool.
3. Dumpar SDK (Dumper-7/UE4SS/patterns) para structs/offsets.
4. Mapear: LocalPlayer, PlayerController, Pawn, Camera, Health/Team.
5. Implementar leitura (externo) ou interno (hook PostRender/Present).
6. ESP: world-to-screen via matriz camera.
7. Versionar offsets/patterns por build.

## Pontos criticos
- FNamePool (UE4.23+), TUObjectArray layout, process event index.
- Anti-cheat pode bloquear handle/memoria.

## Criterio de pronto
- SDK/offsets corretos para build, ESP/feature estavel, sem leak/stale pointer.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
