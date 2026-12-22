# Criador de Patcher/Loader Distribuivel

## Fluxo
1. Definir alvo exato (arquivo, hash/build, versao).
2. Extrair diff minimo (bytes/offsets ou arquivo substituido).
3. Gerar patcher: verifica hash -> backup -> aplica patch -> confirma.
4. Incluir modo restore.
5. Logar resultado.

## Regras
- Nunca patchar arquivo/hash errado.
- Sempre criar backup.
- Mostrar antes/depois (offset/bytes).
- Se integridade existir, avisar/usar rota compativel.

## Criterio de pronto
- Patcher aplica em copia limpa da build correta e restore funciona.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
