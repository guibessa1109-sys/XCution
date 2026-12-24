//! XCution — workspace de IA local-first.
//!
//! App 100% Rust: UI em egui/eframe, inferência via llama.cpp (FFI),
//! downloads GGUF do Hugging Face, biblioteca local, skills de política,
//! ferramentas nativas e servidor MCP local. Sem contas, sem API keys,
//! sem backend.

mod app;
mod catalog;
mod chat;
mod device;
mod download;
mod engine;
mod gguf;
mod icons;
mod library;
mod mcp;
mod models;
mod settings;
mod skills;
mod storage;
mod theme;
mod tools;

pub use app::XCutionApp;

/// Resolve o diretório de dados do app (privado). Em Android usa o
/// `internal_data_path()` do AndroidApp; fora dele (dev/teste) cai num
/// diretório temporário estável.
fn resolve_data_dir(internal: Option<std::path::PathBuf>) -> std::path::PathBuf {
    if let Some(p) = internal {
        return p;
    }
    std::env::temp_dir().join("xcution-data")
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("XCution"),
    );

    // Captura os paths ANTES de mover o AndroidApp para o eframe.
    let data_dir = resolve_data_dir(app.internal_data_path());
    let export_dir = app.external_data_path();
    // Ponte JNI: VM + Activity + despachante para a thread principal Java.
    let app_for_main = app.clone();
    let dispatch: Box<
        dyn Fn(Box<dyn FnOnce() + Send + 'static>) + Send + Sync + 'static,
    > = Box::new(move |job| {
        app_for_main.run_on_java_main_thread(Box::new(job));
    });
    storage::init_android(
        app.vm_as_ptr() as usize,
        app.activity_as_ptr() as usize,
        dispatch,
    );
    storage::setup_window();
    storage::setup_ime_mode();
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        log::error!("falha ao criar data_dir: {e}");
    }
    log::info!(
        "XCution {} starting; data_dir={}",
        env!("CARGO_PKG_VERSION"),
        data_dir.display()
    );

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    let result = eframe::run_native(
        "XCution",
        options,
        Box::new(move |cc| {
            Ok(Box::new(XCutionApp::new(
                cc,
                data_dir.clone(),
                export_dir.clone(),
            )))
        }),
    );
    if let Err(err) = result {
        log::error!("XCution failed to start: {err}");
    }
}