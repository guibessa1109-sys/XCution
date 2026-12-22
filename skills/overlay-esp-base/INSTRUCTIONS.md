# Base Overlay/ESP ImGui DX9-DX11

## Fluxo
1. Escolher vetor: interno (hook render) ou externo (overlay transparente).
2. Hook render (DX9 EndScene / DX11 Present/ResizeBuffers).
3. Inicializar ImGui (Win32 + renderer).
4. Criar menu + toggles + hotkeys.
5. Loop de dados separado do render.
6. ESP: world-to-screen + boxes/lines/text.

## Regras
- Salvar original/hook cleanup.
- Tratar resize/device lost.
- Nao desenhar entidade invalida.
- Validar ponteiros antes do frame.

## Criterio de pronto
- Overlay abre, menu funciona, hook estavel, unload limpo.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
