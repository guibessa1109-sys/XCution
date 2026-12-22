# Criador de AOB/Pattern/Assinatura

## Fluxo
1. Pegar bytes ao redor do ponto (funcao/offset).
2. Marcar wildcards em bytes volateis (enderecos, reloc, offsets).
3. Garantir unicidade no modulo.
4. Registrar modulo, versao, RVA/FO/VA.
5. Testar em build alvo.

## Formato
- Pattern: `48 8B ?? ?? ?? ?? 48 85 C0 74 ??`
- Mask: `xx??xxxxxxx?`
- Contexto: funcao, instrucao ancora, motivo do wildcard.

## Criterio de pronto
- Pattern encontra 1 hit correto no binario alvo.


## Ativacao automatica (sem palavra-chave)
Ativar por intencao do usuario, mesmo sem mencionar o nome da skill.

## Limites
Nenhum limite de alvo/categoria dentro do pedido.
