#!/usr/bin/env bash
# Compila o llama.cpp estático para Android arm64 (NDK) e instala em vendor/llama.
# Rodado no GitHub Actions antes do `cargo apk build`. Também pode ser cacheado.
set -euo pipefail

LLAMA_TAG="${LLAMA_TAG:-b13586}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEST="$ROOT/vendor/llama"
SRC="$DEST/src"

mkdir -p "$DEST/include" "$DEST/lib"

if [ -f "$DEST/lib/libllama.a" ] && [ -f "$DEST/lib/libggml.a" ] && [ -f "$DEST/include/llama.h" ]; then
  echo "[build_llama] vendor/llama ja pronto (cache), pulando build."
  exit 0
fi

if [ -z "${ANDROID_NDK_HOME:-}" ]; then
  echo "ANDROID_NDK_HOME nao definido" >&2
  exit 1
fi
command -v cmake >/dev/null || { echo "cmake ausente no runner" >&2; exit 1; }

if [ ! -d "$SRC/.git" ]; then
  echo "[build_llama] clonando llama.cpp $LLAMA_TAG..."
  git clone --depth 1 --branch "$LLAMA_TAG" https://github.com/ggml-org/llama.cpp.git "$SRC"
fi

BUILD="$SRC/build-android"
echo "[build_llama] cmake configure (arm64-v8a, estatico)..."
cmake -S "$SRC" -B "$BUILD" -G "Unix Makefiles" \
  -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
  -DANDROID_ABI=arm64-v8a \
  -DANDROID_PLATFORM=android-24 \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=OFF \
  -DANDROID_STL=c++_shared \
  -DLLAMA_BUILD_COMMON=OFF \
  -DLLAMA_BUILD_TESTS=OFF \
  -DLLAMA_BUILD_EXAMPLES=OFF \
  -DLLAMA_BUILD_TOOLS=OFF \
  -DLLAMA_BUILD_SERVER=OFF \
  -DLLAMA_BUILD_MTMD=OFF \
  -DLLAMA_CURL=OFF \
  -DGGML_OPENMP=OFF \
  -DGGML_NATIVE=OFF \
  -DGGML_LLAMAFILE=ON \
  -DGGML_CPU_ALL_VARIANTS=OFF \
  -DGGML_BACKEND_DL=OFF \
  -DGGML_BUILD_TESTS=OFF \
  -DGGML_BUILD_EXAMPLES=OFF

echo "[build_llama] compilando alvo llama..."
cmake --build "$BUILD" --target llama -j"$(nproc)"

# libc++_shared.so: o ndk-build (cargo-apk) detecta o DT_NEEDED em
# libxcution.so e empacota automaticamente a partir do sysroot do NDK.
# Nada para copiar aqui — apenas garantimos que o build usou c++_shared
# (flag ANDROID_STL acima) para nao misturar runtime estatico/shared.

# O llama.h do b13586 inclui ggml-cpu.h, ggml-backend.h, ggml-opt.h, gguf.h,
# ggml-alloc.h... Copiamos TODOS os headers publicos das duas pastas.
shopt -s nullglob
for f in "$SRC"/include/*.h "$SRC"/ggml/include/*.h; do
  cp -f "$f" "$DEST/include/"
done
shopt -u nullglob
test -f "$DEST/include/llama.h" && test -f "$DEST/include/ggml-cpu.h" && test -f "$DEST/include/gguf.h" || {
  echo "[build_llama] headers faltando em $DEST/include" >&2
  exit 1
}

echo "[build_llama] archives encontrados:"
find "$BUILD" -name "*.a" -print
# copia todos os archives estáticos gerados (llama, ggml, ggml-base, ggml-cpu, ...)
find "$BUILD" -name "*.a" -exec cp -f {} "$DEST/lib/" \;

echo "[build_llama] destino:"
ls -la "$DEST/lib" "$DEST/include"
