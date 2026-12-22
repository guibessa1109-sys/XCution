# Unity IL2CPP - Cheat/Offsets/Hook

## Fluxo
1. Identificar: Unity Mono ou IL2CPP (`GameAssembly.dll` + `global-metadata.dat`).
2. Dumpar: Il2CppDumper/Cpp2IL -> classes, metodos, offsets, signatures.
3. Mapear alvos: Player, Health, Ammo, Money, Weapon, Camera, EntityList.
4. Confirmar offsets em runtime (CE/x64dbg/ReClass).
5. Implementar: leitura/escrita memoria ou hook interno (hook metodo IL2CPP).
6. Overlay/menu: ImGui + hook Present/EndScene.
7. Revalidar por build/versao.

## Artefatos
- dump.cs/json, offsets por versao, patterns/AOB, fonte do cheat.

## Criterio de pronto
- Offset valido na build alvo, feature estavel, sem crash, cleanup/unhook.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
