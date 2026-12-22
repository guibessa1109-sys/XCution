# Catálogo de modelos — resumo legível

Fonte da verdade: `catalog/models.json` (embutido no APK). Dados verificados via API do Hugging Face em 2026-12-21.

## Linhas cobertas

### Qwen 3 (Apache-2.0)
| Modelo | Quant | Arquivo | Tamanho | ctx nativo | Onde roda |
|---|---|---|---|---|---|
| Qwen3 0.6B | Q4_K_M | `Qwen3-0.6B-Q4_K_M.gguf` | 0,40 GB | 32k | qualquer celular (RODA) |
| Qwen3 1.7B | Q4_K_M | `Qwen3-1.7B-Q4_K_M.gguf` | 1,11 GB | 32k | 4 GB+ (RODA/APERTADO) |
| Qwen3 4B | Q4_K_M | `Qwen3-4B-Q4_K_M.gguf` | 2,50 GB | 32k | 8 GB+ (RODA) |
| Qwen3 8B | Q4_K_M | `Qwen3-8B-Q4_K_M.gguf` | 5,03 GB | 40k | 12 GB+ |
| Qwen3 14B | Q4_K_M | `Qwen3-14B-Q4_K_M.gguf` | 9,00 GB | 40k | 12–16 GB (APERTADO/PC) |
| Qwen3 30B-A3B (MoE 3B) | Q4_K_M | `Qwen3-30B-A3B-Q4_K_M.gguf` | 18,56 GB | 40k | 24 GB (PC/APERTADO) |
| Qwen3 32B | Q4_K_M | `Qwen3-32B-Q4_K_M.gguf` | 19,76 GB | 40k | 24 GB (PC) |
| Qwen3 235B-A22B | Q4_K_M | shards | ~142 GB | 40k | REQUER PC |

Repos: `unsloth/Qwen3-*-GGUF` (235B: resolver shards na Fase 1).

### Gemma 4 (Gemma Terms of Use)
| Modelo | Quant | Tamanho | ctx nativo | Onde roda |
|---|---|---|---|---|
| Gemma 4 E2B | Q4_K_M | 3,11 GB | 131k | 8 GB+ |
| Gemma 4 E4B | Q4_K_M | 4,98 GB | 131k | 12 GB |
| Gemma 4 12B | Q4_K_M | 7,12 GB | 131k | 12–16 GB (APERTADO) |
| Gemma 4 26B-A4B (MoE 4B) | UD-Q4_K_M | 16,95 GB | 131k | REQUER PC |
| Gemma 4 31B | Q4_K_M | 18,32 GB | 131k | REQUER PC |

Repos: `unsloth/gemma-4-*-it-GGUF`.

### Mistral 5 (licença Mistral)
| Modelo | Quant | Tamanho | Onde roda |
|---|---|---|---|
| Mistral 5 Nano 95B-A7B | Q2_K | 36,25 GB | REQUER PC |
| Mistral 5 Flash 422B-A24B | MXFP4 | 243 GB | REQUER PC |

Repos: `antirez/mistral-5-nano-gguf`, `antirez/mistral-5-flash-gguf`.

### NVIDIA Nemotron (linha 3.5, NVIDIA Open Model License)
| Modelo | Quant | Tamanho | Onde roda |
|---|---|---|---|
| Nemotron 3.5 Bolt E4B | UD-Q4_K_XL | 5,06 GB | 12 GB (APERTADO) |
| Nemotron 3.5 Lightning 30B-A3B | Q4_0 | 18,90 GB | REQUER PC |

### gpt-oss 120B (Apache-2.0)
| Modelo | Quant | Tamanho | Onde roda |
|---|---|---|---|
| gpt-oss 120B (MoE 5,1B ativos) | MXFP4 | ~63 GB | REQUER PC |

Repo: `ggml-org/gpt-oss-120b-GGUF`.

### Kimi K3 (licença Moonshot)
| Modelo | Quant | Tamanho | Onde roda |
|---|---|---|---|
| Kimi K3 (MoE) | UD-Q2_K_XL | ~600 GB (shards) | REQUER PC |

Repo: `unsloth/Kimi-K3-GGUF` (shards por quantização).

## Critério de classificação

- `REQUER PC`: > 40B parâmetros, ativos > 40B ou arquivo > 30 GB.
- `RODA`: pegada (peso + KV q4_0 no contexto nativo + 0,35 GB) ≤ 65% da RAM total.
- `APERTADO`: ≤ 125% da RAM total (usa swap).
- `NÃO CABE AQUI`: acima disso, mas habilitável em aparelho maior.
