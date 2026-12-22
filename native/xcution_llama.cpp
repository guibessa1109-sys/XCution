// XCution — ponte C ABI entre o app Rust e o llama.cpp (b13586).
//
// Compilada apenas no build Android (build.rs) quando os archives estáticos
// de vendor/llama/lib existem. Local: mmap (load_mode MMAP), contexto nativo
// (n_ctx = 0), KV cache F16/Q8_0/Q4_0, batch estendido (llama_process).
//
// Nada aqui acessa rede, filesystem além do modelo ou qualquer backend remoto.

#include "llama.h"
#include "ggml.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

#if defined(__GNUC__)
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#endif

extern "C" {

typedef void (*xc_piece_cb)(void * user, const char * piece, int32_t len);
typedef int32_t (*xc_stop_cb)(void * user);
typedef void (*xc_log_cb)(void * user, int32_t level, const char * msg, int32_t len);

struct xc_load_info {
    int32_t ok;
    int32_t n_ctx_train;
    int32_t n_ctx;
    int32_t reserved;
    int64_t model_size;
    char error[256];
};

struct xc_handle {
    llama_model * model;
    llama_context * ctx;
    const llama_vocab * vocab;
    int32_t n_ctx;
    int32_t n_batch;
};

static const int32_t XC_N_BATCH = 512;

static xc_log_cb g_log_cb = nullptr;
static void * g_log_user = nullptr;

static void xc_log_trampoline(enum ggml_log_level level, const char * text, void * user) {
    (void) user;
    if (g_log_cb && text) {
        g_log_cb(g_log_user, (int32_t) level, text, (int32_t) std::strlen(text));
    }
}

void xc_set_log_callback(xc_log_cb cb, void * user) {
    g_log_cb = cb;
    g_log_user = user;
    llama_log_set(xc_log_trampoline, nullptr);
    ggml_log_set(xc_log_trampoline, nullptr);
}

void xc_backend_init(void) {
    llama_backend_init();
}

void xc_backend_free(void) {
    llama_backend_free();
}

// kv_type: 0 = F16, 1 = Q8_0, 2 = Q4_0. n_ctx = 0 => contexto nativo do modelo.
void * xc_load(const char * path, int32_t n_threads, int32_t kv_type, uint32_t n_ctx, xc_load_info * out) {
    if (out) {
        std::memset(out, 0, sizeof(*out));
    }
    if (!path || !out) {
        return nullptr;
    }

    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    mp.load_mode = LLAMA_LOAD_MODE_MMAP;

    llama_model * model = llama_model_load_from_file(path, mp);
    if (!model) {
        std::snprintf(out->error, sizeof(out->error),
                      "falha ao carregar o GGUF (arquivo invalido, corrompido ou sem memoria)");
        return nullptr;
    }

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = n_ctx; // 0 = contexto nativo de treino do modelo
    cp.n_batch = XC_N_BATCH;
    cp.n_ubatch = XC_N_BATCH;
    cp.n_threads = n_threads > 0 ? n_threads : 4;
    cp.n_threads_batch = cp.n_threads;
    cp.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_AUTO;
    cp.no_perf = true;
    if (kv_type == 1) {
        cp.type_k = GGML_TYPE_Q8_0;
        cp.type_v = GGML_TYPE_Q8_0;
    } else if (kv_type == 2) {
        cp.type_k = GGML_TYPE_Q4_0;
        cp.type_v = GGML_TYPE_Q4_0;
    } else {
        cp.type_k = GGML_TYPE_F16;
        cp.type_v = GGML_TYPE_F16;
    }

    llama_context * ctx = llama_init_from_model(model, cp);
    if (!ctx) {
        llama_model_free(model);
        std::snprintf(out->error, sizeof(out->error),
                      "falha ao criar o contexto (RAM insuficiente para o KV cache nativo)");
        return nullptr;
    }

    xc_handle * h = new xc_handle();
    h->model = model;
    h->ctx = ctx;
    h->vocab = llama_model_get_vocab(model);
    h->n_ctx = (int32_t) llama_n_ctx(ctx);
    h->n_batch = XC_N_BATCH;

    out->ok = 1;
    out->n_ctx_train = llama_model_n_ctx_train(model);
    out->n_ctx = h->n_ctx;
    out->model_size = (int64_t) llama_model_size(model);
    return h;
}

void xc_free(void * handle) {
    xc_handle * h = (xc_handle *) handle;
    if (!h) {
        return;
    }
    if (h->ctx) {
        llama_free(h->ctx);
    }
    if (h->model) {
        llama_model_free(h->model);
    }
    delete h;
}

// Aplica o template de chat embutido no GGUF. out == nullptr/out_len == 0
// retorna o tamanho necessario. Retorno negativo = template nao suportado.
int32_t xc_format_chat(void * handle, const char * const * roles, const char * const * contents,
                       int32_t n_msg, int32_t add_assistant, char * out, int32_t out_len) {
    xc_handle * h = (xc_handle *) handle;
    if (!h || n_msg < 0) {
        return -1;
    }
    const char * tmpl = llama_model_chat_template(h->model, nullptr);
    std::vector<llama_chat_message> msgs((size_t) n_msg);
    for (int32_t i = 0; i < n_msg; ++i) {
        msgs[(size_t) i].role = roles[i] ? roles[i] : "user";
        msgs[(size_t) i].content = contents[i] ? contents[i] : "";
    }
    return llama_chat_apply_template(tmpl, msgs.data(), (size_t) n_msg,
                                     add_assistant != 0, out, out_len);
}

int32_t xc_count_tokens(void * handle, const char * text, int32_t text_len) {
    xc_handle * h = (xc_handle *) handle;
    if (!h || !text || text_len < 0) {
        return -1;
    }
    int32_t n = llama_tokenize(h->vocab, text, text_len, nullptr, 0, false, true);
    return n < 0 ? -n : n;
}

static void batch_set_tokens(llama_batch_ext * batch, const llama_token * tokens, int32_t n_tokens, llama_pos pos_0) {
    llama_batch_ext_clear(batch);
    for (int32_t i = 0; i < n_tokens; ++i) {
        const int32_t idx = llama_batch_ext_add_token(batch, 0, tokens[i]);
        if (idx < 0) {
            continue;
        }
        const llama_pos pos = pos_0 + i;
        llama_batch_ext_set_pos(batch, idx, &pos);
    }
    llama_batch_ext_set_output_logits(batch, n_tokens - 1, true);
}

// Maior prefixo de `s` que e UTF-8 valido e completo. Ignora bytes invalidos
// isolados para nunca travar o streaming.
static size_t utf8_valid_prefix(const std::string & s) {
    size_t i = 0;
    const size_t n = s.size();
    while (i < n) {
        const unsigned char c = (unsigned char) s[i];
        size_t len = 0;
        if (c < 0x80) {
            len = 1;
        } else if ((c & 0xE0) == 0xC0) {
            len = 2;
        } else if ((c & 0xF0) == 0xE0) {
            len = 3;
        } else if ((c & 0xF8) == 0xF0) {
            len = 4;
        } else {
            i += 1;
            continue;
        }
        if (i + len > n) {
            break;
        }
        bool ok = true;
        for (size_t k = 1; k < len; ++k) {
            if (((unsigned char) s[i + k] & 0xC0) != 0x80) {
                ok = false;
                break;
            }
        }
        if (!ok) {
            i += 1;
            continue;
        }
        i += len;
    }
    return i;
}

// Gera a partir de um prompt JA formatado (xc_format_chat ou fallback).
// Retorna: 0 = ok (inclui parada por cancelamento), -2 = contexto cheio,
//          -1/-3/-4 = erros. out_gen_tokens recebe os tokens gerados.
int32_t xc_generate(void * handle,
                    const char * prompt, int32_t prompt_len,
                    int32_t max_tokens, float temp, float top_p, int32_t top_k,
                    float repeat_penalty, uint32_t seed,
                    xc_piece_cb on_piece, void * user, xc_stop_cb should_stop,
                    int32_t * out_prompt_tokens, int32_t * out_gen_tokens,
                    char * err, int32_t err_len) {
    xc_handle * h = (xc_handle *) handle;
    auto fail = [&](int32_t code, const char * msg) -> int32_t {
        if (err && err_len > 0) {
            std::snprintf(err, (size_t) err_len, "%s", msg);
        }
        return code;
    };
    if (!h || !prompt || prompt_len < 0) {
        return fail(-1, "handle ou prompt invalido");
    }
    if (out_prompt_tokens) *out_prompt_tokens = 0;
    if (out_gen_tokens) *out_gen_tokens = 0;

    llama_memory_clear(llama_get_memory(h->ctx), true);

    int32_t cap = prompt_len + 64;
    std::vector<llama_token> tokens((size_t) cap);
    int32_t n = llama_tokenize(h->vocab, prompt, prompt_len, tokens.data(), cap, true, true);
    if (n < 0) {
        cap = -n + 16;
        tokens.resize((size_t) cap);
        n = llama_tokenize(h->vocab, prompt, prompt_len, tokens.data(), cap, true, true);
    }
    if (n < 0) {
        return fail(-1, "falha ao tokenizar o prompt");
    }
    tokens.resize((size_t) n);
    if (out_prompt_tokens) *out_prompt_tokens = n;

    if (n <= 0) {
        return fail(-1, "prompt vazio");
    }
    if (n >= h->n_ctx) {
        return fail(-2, "contexto nativo cheio: o prompt excede o contexto do modelo");
    }
    int32_t max_gen = max_tokens;
    if (max_gen <= 0 || n + max_gen > h->n_ctx) {
        max_gen = h->n_ctx - n;
    }

    llama_sampler * smpl = nullptr;
    if (temp <= 0.0f) {
        llama_sampler_chain_params sp = llama_sampler_chain_default_params();
        sp.no_perf = true;
        smpl = llama_sampler_chain_init(sp);
        llama_sampler_chain_add(smpl, llama_sampler_init_greedy());
    } else {
        llama_sampler_chain_params sp = llama_sampler_chain_default_params();
        sp.no_perf = true;
        smpl = llama_sampler_chain_init(sp);
        if (repeat_penalty > 1.0001f) {
            llama_sampler_chain_add(smpl, llama_sampler_init_penalties(
                llama_vocab_n_tokens(h->vocab), 64, repeat_penalty, 0.0f, 0.0f));
        }
        if (top_k > 0) {
            llama_sampler_chain_add(smpl, llama_sampler_init_top_k(top_k));
        }
        if (top_p > 0.0f && top_p < 1.0f) {
            llama_sampler_chain_add(smpl, llama_sampler_init_top_p(top_p, 1));
        }
        llama_sampler_chain_add(smpl, llama_sampler_init_temp(temp));
        llama_sampler_chain_add(smpl, llama_sampler_init_dist(seed));
    }

    llama_batch_ext * batch = llama_batch_ext_init(h->ctx);
    if (!batch) {
        llama_sampler_free(smpl);
        return fail(-3, "falha ao alocar batch");
    }

    int32_t pos = 0;
    for (int32_t off = 0; off < n; off += h->n_batch) {
        const int32_t cnt = std::min(h->n_batch, n - off);
        batch_set_tokens(batch, tokens.data() + off, cnt, pos);
        pos += cnt;
        const int32_t rc = llama_process(h->ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
        if (rc != 0) {
            llama_batch_ext_free(batch);
            llama_sampler_free(smpl);
            return fail(-3, "falha ao processar o prompt (memoria insuficiente?)");
        }
    }

    std::string pending;
    int32_t generated = 0;
    int32_t rc_final = 0;

    while (generated < max_gen) {
        if (should_stop && should_stop(user)) {
            break;
        }
        const llama_token id = llama_sampler_sample(smpl, h->ctx, -1);
        if (llama_vocab_is_eog(h->vocab, id)) {
            break;
        }

        char buf[256];
        const int32_t np = llama_token_to_piece(h->vocab, id, buf, (int32_t) sizeof(buf), 0, true);
        if (np > 0) {
            pending.append(buf, (size_t) np);
            const size_t cut = utf8_valid_prefix(pending);
            if (cut > 0) {
                if (on_piece) {
                    on_piece(user, pending.data(), (int32_t) cut);
                }
                pending.erase(0, cut);
            }
        }
        generated += 1;

        if (generated >= max_gen || pos >= h->n_ctx) {
            break;
        }
        if (should_stop && should_stop(user)) {
            break;
        }

        batch_set_tokens(batch, &id, 1, pos);
        pos += 1;
        const int32_t rc = llama_process(h->ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
        if (rc != 0) {
            rc_final = -4;
            if (err && err_len > 0) {
                std::snprintf(err, (size_t) err_len, "falha ao decodificar token gerado");
            }
            break;
        }
    }

    if (!pending.empty() && on_piece) {
        on_piece(user, pending.data(), (int32_t) pending.size());
    }
    if (out_gen_tokens) *out_gen_tokens = generated;

    llama_batch_ext_free(batch);
    llama_sampler_free(smpl);
    return rc_final;
}

} // extern "C"
