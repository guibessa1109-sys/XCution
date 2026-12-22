//! XCution — workspace de IA local-first.
//!
//! App 100% Rust (UI em egui/eframe). O motor de inferência (llama.cpp via FFI)
//! entra na Fase 1; esta casca já valida a cadeia de build Android.

mod app;
mod catalog;
mod device;
mod icons;
mod theme;

pub use app::XCutionApp;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("XCution"),
    );
    log::info!("XCution starting (Phase 0)");

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "XCution",
        options,
        Box::new(|cc| Ok(Box::new(XCutionApp::new(cc)))),
    ) {
        log::error!("XCution failed to start: {err}");
    }
}
