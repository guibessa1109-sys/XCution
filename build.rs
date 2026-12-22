//! Build script do XCution.
//!
//! No CI Android, `scripts/ci/build_llama.sh` gera:
//!   vendor/llama/include/{llama.h,ggml.h}
//!   vendor/llama/lib/lib*.a   (llama + ggml estáticos, NDK arm64)
//!
//! Se esses arquivos existirem, compilamos a ponte C++ (`native/xcution_llama.cpp`)
//! e linkamos os archives estáticos na `libxcution.so`. Caso contrário (ex.:
//! `cargo check` local sem NDK), o app compila sem o motor e a UI informa isso.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=native/xcution_llama.cpp");
    println!("cargo:rerun-if-env-changed=XCUTION_LLAMA_DIR");
    println!("cargo:rerun-if-env-changed=XCUTION_DISABLE_LLAMA");
    println!("cargo:rustc-check-cfg=cfg(xcution_no_llama)");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "android" {
        println!("cargo:rustc-cfg=xcution_no_llama");
        return;
    }
    if env::var("XCUTION_DISABLE_LLAMA").is_ok() {
        println!("cargo:rustc-cfg=xcution_no_llama");
        return;
    }

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let llama_dir = env::var("XCUTION_LLAMA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("vendor").join("llama"));
    let lib_dir = llama_dir.join("lib");
    let include_dir = llama_dir.join("include");

    let llama_a = lib_dir.join("libllama.a");
    if !llama_a.exists() {
        println!(
            "cargo:warning=libllama.a nao encontrado em {} — XCution sera compilado SEM o motor local (Fase 1 depende do CI para gerar vendor/llama).",
            lib_dir.display()
        );
        println!("cargo:rustc-cfg=xcution_no_llama");
        return;
    }

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .warnings(false)
        .file(manifest.join("native").join("xcution_llama.cpp"))
        .include(&include_dir)
        .include(&lib_dir)
        .flag_if_supported("-Wno-deprecated-declarations")
        .flag_if_supported("-fno-rtti")
        .cpp_link_stdlib("c++_shared");
    build.compile("xcution_llama");

    // Ordem importa para archives estáticos: dependentes antes das dependências.
    // A ponte (libxcution_llama.a) já foi emitida pelo cc acima.
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    let ordered = ["llama", "ggml", "ggml-cpu", "ggml-base"];
    let mut emitted: Vec<String> = Vec::new();
    for name in ordered {
        if lib_dir.join(format!("lib{name}.a")).exists() {
            println!("cargo:rustc-link-lib=static={name}");
            emitted.push(name.to_string());
        }
    }
    // Quaisquer outros archives (ex.: variantes de backend) entram depois.
    if let Ok(entries) = std::fs::read_dir(&lib_dir) {
        let mut extra: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let p = e.path();
                let fname = p.file_name()?.to_str()?.to_string();
                let stem = fname.strip_prefix("lib")?.strip_suffix(".a")?.to_string();
                Some(stem)
            })
            .filter(|stem| !emitted.iter().any(|x| x == stem))
            .collect();
        extra.sort();
        for name in extra {
            println!("cargo:rustc-link-lib=static={name}");
        }
    }
    // Dependencias de sistema do ggml no Android (NDK sysroot).
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-lib=dl");
    println!("cargo:rustc-link-lib=log");
    println!("cargo:rerun-if-changed={}", lib_dir.display());
}
