# Modelos

O catálogo fica em `catalog/models.json` e é embutido no APK. Cada entrada declara: parâmetros, ativos (MoE), quantização, tamanho, **contexto nativo**, KV cache estimado, licença, repo e arquivo GGUF no Hugging Face.

## Linhas pedidas

| Linha | Status no HF (2026-12-21, 1M em 2026-12-23) | Observação |
|---|---|---|
| Mistral 5 | Nano 95B-A7B, Flash 422B-A24B | Só PC/servidor (36 GB+ / 243 GB) |
| Qwen 3 | 0.6B, 1.7B, 4B, 8B, 14B, 32B, 30B-A3B, 235B-A22B | 0.6B–1.7B rodam em celular; 4B+ depende da RAM |
| Qwen2.5 1M | 7B Instruct 1M, 14B Instruct 1M (`lmstudio-community`/`tensorblock`) | Grátis, Apache-2.0; contexto nativo ~1.010.000 tokens — por causa disso o KV cache em q4 passa de 13 GB (7B) / 20 GB (14B) perto do limite, então o status no probe quase sempre é APERTADO/NÃO CABE a menos que o contexto usado seja bem menor que o nativo |
| NVIDIA Nemotron 3 | linha atual no HF: Nemotron 3.5 (Bolt E4B, Lightning 30B-A3B) | Bolt E4B ~5 GB; Lightning 18,9 GB (PC/24 GB) |
| gpt-oss 120b | `ggml-org/gpt-oss-120b-GGUF` (~63 GB) | PC/servidor |
| Gemma 4 | E2B, E4B, 12B, 26B-A4B, 31B | E2B/E4B pesados em Q4 (3,1/5,0 GB) + KV grande |
| Kimi K3 | MoE gigante, shards (UD-Q*_K_XL etc.) | PC/servidor (600 GB+) |

> A linha "Nemotron 3" do pedido foi mapeada para a linha disponível no Hugging Face (3.5). Se existir repo `Nemotron 3` específico, é só adicionar ao catálogo.

## Contexto nativo (sem corte)

O XCution **não** limita o contexto: usa o valor nativo do modelo. Como isso custa RAM (KV cache cresce linear com o contexto), o probe calcula dois cenários:

- `q8_0`: KV cache em 8 bits (qualidade quase igual ao FP16)
- `q4_0`: KV cache em 4 bits (cabe mais contexto)

O seletor automático tenta `q8_0` e cai para `q4_0` se necessário (configurável: auto/q8/q4/f16). O tamanho do contexto permanece o nativo (`n_ctx = 0` no llama.cpp).

Quando o GGUF está no aparelho, o app lê o **cabeçalho GGUF** (`*.context_length`, camadas, cabeças GQA) e usa esses valores exatos no probe e no carregamento, substituindo as estimativas do catálogo. O card do modelo mostra `ctx nativo (GGUF)` quando lido do arquivo.

## Licenças

- Qwen3, Qwen2.5 (incl. a linha 1M), gpt-oss: Apache-2.0
- Mistral: Apache-2.0 / licença própria conforme o repo
- Gemma: Gemma Terms of Use (repos `unsloth/gemma-4-*` públicos, sem gate)
- Nemotron: NVIDIA Open Model License
- Kimi: licença própria (ver repo)

O app não redistribui pesos: baixa do Hugging Face no aparelho do usuário ou importa um GGUF local.
