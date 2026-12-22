# Vendorização

## llama.cpp / ggml

- Origem: `https://github.com/ggml-org/llama.cpp` (MIT).
- Forma de integração (Fase 1): crate `llama-cpp-2` em modo `native` (compila llama.cpp com `cmake` + NDK no CI) ou submodule com build script próprio.
- Flags planejadas para Android ARM64: `-DGGML_OPENMP=OFF`, `-DGGML_LLAMAFILE=ON` (quando estável), CPU features detectadas em runtime; `mmap` habilitado por padrão.
- Atualização: fixar tag/commit no CI e registrar aqui a versão usada.

## Crates Rust

- Versões travadas em `Cargo.lock` (commitado).
- Atualizações via PR com `cargo audit` + build no CI antes de merge.

## Assets

- Nenhum asset de terceiros no app: logo e ícones são gerados por `scripts/make_icons.py` e desenhados em código.
