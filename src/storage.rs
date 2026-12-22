//! Acesso ao armazenamento do aparelho (Android) via JNI + galeria de
//! arquivos e miniaturas.
//!
//! Tudo aqui é seguro fora do Android: sem a ponte inicializada (`init_android`
//! só é chamada no `android_main`), as funções viram no-op e o scanner retorna
//! uma lista vazia com aviso. As chamadas JNI ficam em métodos estáticos
//! simples do Android SDK (sem dependências de classes do app), então o código
//! inteiro também é checado no host com `cargo check`.

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use jni::objects::{JObject, JValue};
use jni::{jni_sig, jni_str, Env, JavaVM};
use std::collections::VecDeque;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};
use ahash::{AHashMap, AHashSet};
use rayon::prelude::*;
use smallvec::SmallVec;

pub const APP_PACKAGE: &str = "com.xcution.app";
pub const DEVICE_ROOT: &str = "/storage/emulated/0";
pub const MAX_SCAN_ENTRIES: usize = 10_000;
const MAX_SCAN_DEPTH: usize = 10;
const THUMB_MAX: usize = 96;
const THUMB_SIZE: u32 = 160;

type MainJob = Box<dyn FnOnce() + Send + 'static>;
type Dispatcher = Box<dyn Fn(MainJob) + Send + Sync + 'static>;

struct Bridge {
    vm: usize,
    activity: usize,
    dispatch: Dispatcher,
}

static BRIDGE: OnceLock<RwLock<Option<Arc<Bridge>>>> = OnceLock::new();

fn bridge_slot() -> &'static RwLock<Option<Arc<Bridge>>> {
    BRIDGE.get_or_init(|| RwLock::new(None))
}

fn bridge() -> Option<Arc<Bridge>> {
    bridge_slot().read().ok().and_then(|g| g.clone())
}

/// Registra a ponte JNI capturada no `android_main` (VM, Activity e o
/// despachante para a thread principal Java do `android-activity`).
pub fn init_android(vm: usize, activity: usize, dispatch: Dispatcher) {
    if let Ok(mut slot) = bridge_slot().write() {
        *slot = Some(Arc::new(Bridge {
            vm,
            activity,
            dispatch,
        }));
    }
}

/// `true` quando a ponte JNI do Android está ativa.
pub fn is_android() -> bool {
    bridge().is_some()
}

fn clear_exception(env: &mut Env) {
    if env.exception_check() {
        env.exception_describe();
        env.exception_clear();
    }
}

fn sdk_int(env: &mut Env) -> i32 {
    env.get_static_field(
        jni_str!("android/os/Build$VERSION"),
        jni_str!("SDK_INT"),
        jni_sig!(jint),
    )
    .and_then(|v| v.i())
    .unwrap_or(0)
}

/// Anexa a thread atual (nativa) à JVM e roda `f` com a Activity como `JObject`.
fn with_env<T>(
    f: impl FnOnce(&mut Env, &JObject<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let b = bridge()?;
    if b.vm == 0 || b.activity == 0 {
        return None;
    }
    let jvm = unsafe { JavaVM::from_raw(b.vm as *mut jni::sys::JavaVM) };
    let raw_activity: jni::sys::jobject = b.activity as jni::sys::jobject;
    match jvm.attach_current_thread(|env| -> jni::errors::Result<T> {
        let act = unsafe { env.as_cast_raw::<JObject>(&raw_activity)? };
        f(env, act.as_ref())
    }) {
        Ok(v) => Some(v),
        Err(e) => {
            log::warn!("storage JNI falhou: {e:?}");
            None
        }
    }
}

/// Executa `f` na thread principal Java (necessário para Window, startActivity
/// e requestPermissions).
fn run_on_main<F>(f: F)
where
    F: FnOnce(&mut Env, &JObject<'_>) + Send + 'static,
{
    let Some(b) = bridge() else { return };
    if b.vm == 0 || b.activity == 0 {
        return;
    }
    let vm_usize = b.vm;
    let activity_usize = b.activity;
    let job: MainJob = Box::new(move || {
        let vm = vm_usize as *mut jni::sys::JavaVM;
        let raw_activity = activity_usize as jni::sys::jobject;
        let jvm = unsafe { JavaVM::from_raw(vm) };
        let res = jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
            let act = unsafe { env.as_cast_raw::<JObject>(&raw_activity)? };
            f(env, act.as_ref());
            Ok(())
        });
        if let Err(e) = res {
            log::warn!("storage JNI (main) falhou: {e:?}");
        }
    });
    (b.dispatch)(job);
}

fn check_permission(env: &mut Env, act: &JObject<'_>, perm: &str) -> jni::errors::Result<bool> {
    let p = env.new_string(perm)?;
    let v = env
        .call_method(
            act,
            jni_str!("checkSelfPermission"),
            jni_sig!("(Ljava/lang/String;)I"),
            &[JValue::Object(p.as_ref())],
        )?
        .i()?;
    Ok(v == 0)
}

/// Acesso total (todos os arquivos) ao armazenamento compartilhado.
/// API 30+: `MANAGE_EXTERNAL_STORAGE` / `Environment.isExternalStorageManager()`.
/// API 23..29: `READ_EXTERNAL_STORAGE` concedida.
pub fn has_full_storage_access() -> bool {
    if !is_android() {
        return false;
    }
    with_env(|env, act| {
        let sdk = sdk_int(env);
        if sdk >= 30 {
            let res = env
                .call_static_method(
                    jni_str!("android/os/Environment"),
                    jni_str!("isExternalStorageManager"),
                    jni_sig!("()Z"),
                    &[],
                )
                .and_then(|v| v.z());
            match res {
                Ok(v) => Ok(v),
                Err(e) => {
                    clear_exception(env);
                    Err(e)
                }
            }
        } else if sdk >= 23 {
            check_permission(env, act, "android.permission.READ_EXTERNAL_STORAGE")
        } else {
            Ok(true)
        }
    })
    .unwrap_or(false)
}

/// Existe alguma forma de ler o armazenamento (acesso total ou permissão de
/// mídia/imagens). Usado para decidir se o scanner pode rodar.
pub fn has_storage_access() -> bool {
    if !is_android() {
        return false;
    }
    if has_full_storage_access() {
        return true;
    }
    with_env(|env, act| {
        let sdk = sdk_int(env);
        if sdk < 23 {
            return Ok(true);
        }
        let perm = if sdk >= 33 {
            "android.permission.READ_MEDIA_IMAGES"
        } else {
            "android.permission.READ_EXTERNAL_STORAGE"
        };
        check_permission(env, act, perm)
    })
    .unwrap_or(false)
}

fn open_settings_intent(
    env: &mut Env,
    act: &JObject<'_>,
    action: &str,
    uri: Option<&str>,
) -> jni::errors::Result<()> {
    let action_s = env.new_string(action)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(action_s.as_ref())],
    )?;
    if let Some(u) = uri {
        let u_s = env.new_string(u)?;
        let parsed = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(u_s.as_ref())],
            )?
            .l()?;
        env.call_method(
            &intent,
            jni_str!("setData"),
            jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
            &[JValue::Object(&parsed)],
        )?;
    }
    env.call_method(
        act,
        jni_str!("startActivity"),
        jni_sig!("(Landroid/content/Intent;)V"),
        &[JValue::Object(&intent)],
    )?;
    Ok(())
}

fn request_runtime_permission(env: &mut Env, act: &JObject<'_>, perm: &str) -> bool {
    let res = (|| -> jni::errors::Result<()> {
        let ps = env.new_string(perm)?;
        let ps_obj: &JObject<'_> = ps.as_ref();
        let arr = env.new_object_array(1, jni_str!("java/lang/String"), ps_obj)?;
        env.call_method(
            act,
            jni_str!("requestPermissions"),
            jni_sig!("([Ljava/lang/String;I)V"),
            &[JValue::Object(arr.as_ref()), JValue::Int(2001)],
        )?;
        Ok(())
    })();
    if res.is_err() {
        clear_exception(env);
        false
    } else {
        true
    }
}

/// Pede acesso ao armazenamento: no Android 11+ abre a tela de "Acesso a todos
/// os arquivos" do app; em versões menores pede READ_EXTERNAL_STORAGE.
pub fn request_storage_access() {
    run_on_main(|env, act| {
        let sdk = sdk_int(env);
        if sdk >= 30 {
            let pkg_uri = format!("package:{APP_PACKAGE}");
            let first = open_settings_intent(
                env,
                act,
                "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION",
                Some(&pkg_uri),
            );
            if first.is_err() {
                clear_exception(env);
                let second = open_settings_intent(
                    env,
                    act,
                    "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION",
                    None,
                );
                if second.is_err() {
                    clear_exception(env);
                    // Fallback: pelo menos permissão de imagens (API 33+) / storage.
                    let fallback = if sdk >= 33 {
                        "android.permission.READ_MEDIA_IMAGES"
                    } else {
                        "android.permission.READ_EXTERNAL_STORAGE"
                    };
                    request_runtime_permission(env, act, fallback);
                }
            }
        } else if sdk >= 23 {
            request_runtime_permission(env, act, "android.permission.READ_EXTERNAL_STORAGE");
        }
    });
}

/// Reaplica o modo imersivo (útil no onResume do Android).
/// Deve ser chamado sempre que o app voltar ao foreground.
pub fn reapply_immersive_mode() {
    setup_window();
}

/// Configura o modo de teclado (IME) para redimensionar o layout
/// quando o teclado aparecer/desaparecer.
pub fn setup_ime_mode() {
    run_on_main(|env, act| {
        let window = match env.call_method(
            act,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(w) => w,
                Err(e) => {
                    log::warn!("setup_ime_mode: janela nula: {e:?}");
                    clear_exception(env);
                    return;
                }
            },
            Err(e) => {
                log::warn!("setup_ime_mode: getWindow falhou: {e:?}");
                clear_exception(env);
                return;
            }
        };
        // SOFT_INPUT_ADJUST_RESIZE = 0x10
        if env
            .call_method(
                &window,
                jni_str!("setSoftInputMode"),
                jni_sig!("(I)V"),
                &[JValue::Int(0x10)],
            )
            .is_err()
        {
            clear_exception(env);
        }
    });
}

/// Mostra/oculta o teclado virtual programaticamente.
pub fn set_keyboard_visibility(show: bool) {
    let show = show; // Move into closure
    run_on_main(move |env, act| {
        // Get InputMethodManager
        let input_method_str = match env.new_string("input_method") {
            Ok(s) => s,
            Err(e) => {
                clear_exception(env);
                log::warn!("new_string falhou: {e:?}");
                return;
            }
        };
        let imm_obj = match env.call_method(
            act,
            jni_str!("getSystemService"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[JValue::Object(input_method_str.as_ref())],
        ) {
            Ok(v) => match v.l() {
                Ok(o) => o,
                Err(e) => {
                    clear_exception(env);
                    log::warn!("getSystemService falhou: {e:?}");
                    return;
                }
            },
            Err(e) => {
                clear_exception(env);
                log::warn!("getSystemService falhou: {e:?}");
                return;
            }
        };
        
        // Get window token
        let window = match env.call_method(
            act,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(w) => w,
                Err(_) => return,
            },
            Err(_) => return,
        };
        let decor_view = match env.call_method(
            &window,
            jni_str!("getDecorView"),
            jni_sig!("()Landroid/view/View;"),
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(dv) => dv,
                Err(_) => return,
            },
            Err(_) => return,
        };
        let token = match env.call_method(
            &decor_view,
            jni_str!("getWindowToken"),
            jni_sig!("()Landroid/os/IBinder;"),
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(t) => t,
                Err(_) => return,
            },
            Err(_) => return,
        };
        
        if show {
            let _ = env.call_method(
                &imm_obj,
                jni_str!("showSoftInput"),
                jni_sig!("(Landroid/view/View;I)Z"),
                &[JValue::Object(&act), JValue::Int(0)],
            );
        } else {
            let _ = env.call_method(
                &imm_obj,
                jni_str!("hideSoftInputFromWindow"),
                jni_sig!("(Landroid/os/IBinder;I)Z"),
                &[JValue::Object(&token), JValue::Int(0)],
            );
        }
    });
}



/// Configura a janela: modo de teclado com resize, barras do sistema com a cor
/// de fundo do app e `decorFitsSystemWindows` (evita a barra de navegação
/// cobrindo o compositor). Deve rodar na thread principal Java.
pub fn setup_window() {
    run_on_main(|env, act| {
        let window = match env.call_method(
            act,
            jni_str!("getWindow"),
            jni_sig!("()Landroid/view/Window;"),
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(w) => w,
                Err(e) => {
                    log::warn!("setup_window: janela nula: {e:?}");
                    clear_exception(env);
                    return;
                }
            },
            Err(e) => {
                log::warn!("setup_window: getWindow falhou: {e:?}");
                clear_exception(env);
                return;
            }
        };
        let sdk = sdk_int(env);
        // SOFT_INPUT_ADJUST_RESIZE = 0x10
        if env
            .call_method(
                &window,
                jni_str!("setSoftInputMode"),
                jni_sig!("(I)V"),
                &[JValue::Int(0x10)],
            )
            .is_err()
        {
            clear_exception(env);
        }
        if sdk >= 30 {
            if env
                .call_method(
                    &window,
                    jni_str!("setDecorFitsSystemWindows"),
                    jni_sig!("(Z)V"),
                    &[JValue::Bool(true as jni::sys::jboolean)],
                )
                .is_err()
            {
                clear_exception(env);
            }
            if env
                .call_method(
                    &window,
                    jni_str!("setNavigationBarContrastEnforced"),
                    jni_sig!("(Z)V"),
                    &[JValue::Bool(false as jni::sys::jboolean)],
                )
                .is_err()
            {
                clear_exception(env);
            }
        }
        let bg: i32 = 0xFF0A0A0C_u32 as i32;
        if env
            .call_method(
                &window,
                jni_str!("setStatusBarColor"),
                jni_sig!("(I)V"),
                &[JValue::Int(bg)],
            )
            .is_err()
        {
            clear_exception(env);
        }
        if env
            .call_method(
                &window,
                jni_str!("setNavigationBarColor"),
                jni_sig!("(I)V"),
                &[JValue::Int(bg)],
            )
            .is_err()
        {
            clear_exception(env);
        }

        // Immersive mode: PROPER sticky mode - bars auto-hide but reappear on swipe from edge
        // Key: setDecorFitsSystemWindows(true) so layout doesn't go under bars
        // For API 30+: use WindowInsetsController with BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        // For API 19-29: use legacy flags with IMMERSIVE_STICKY
        
        // First, ensure decor fits system windows so content doesn't go under bars
        if sdk >= 30 {
            if env
                .call_method(
                    &window,
                    jni_str!("setDecorFitsSystemWindows"),
                    jni_sig!("(Z)V"),
                    &[JValue::Bool(true as jni::sys::jboolean)],
                )
                .is_err()
            {
                clear_exception(env);
            }
        }

        if sdk >= 30 {
            let insets_controller = match env.call_method(
                &window,
                jni_str!("getInsetsController"),
                jni_sig!("()Landroid/view/WindowInsetsController;"),
                &[],
            ) {
                Ok(v) => match v.l() {
                    Ok(ic) => ic,
                    Err(_) => {
                        clear_exception(env);
                        return;
                    }
                },
                Err(_) => {
                    clear_exception(env);
                    return;
                }
            };
            // CRITICAL: Set behavior to SHOW bars on swipe (transient)
            // BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE = 1
            let _ = env.call_method(
                &insets_controller,
                jni_str!("setSystemBarsBehavior"),
                jni_sig!("(I)V"),
                &[JValue::Int(1)],
            );
            // Initially hide bars - they will reappear on swipe from edge due to sticky behavior
            let _ = env.call_method(
                &insets_controller,
                jni_str!("hide"),
                jni_sig!("(I)V"),
                &[JValue::Int(0x3)], // Type.statusBars() | Type.navigationBars()
            );
        } else if sdk >= 19 {
            // Legacy immersive STICKY mode (API 19-29)
            let decor_view = match env.call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            ) {
                Ok(v) => match v.l() {
                    Ok(dv) => dv,
                    Err(e) => {
                        clear_exception(env);
                        log::warn!("getDecorView falhou: {e:?}");
                        return;
                    }
                },
                Err(e) => {
                    clear_exception(env);
                    log::warn!("getDecorView falhou: {e:?}");
                    return;
                }
            };
            // IMMERSIVE_STICKY (0x1000) | HIDE_NAVIGATION (0x2) | FULLSCREEN (0x4)
            // | LAYOUT_STABLE (0x100) | LAYOUT_HIDE_NAVIGATION (0x200) | LAYOUT_FULLSCREEN (0x400)
            let flags = 0x1000 | 0x2 | 0x4 | 0x100 | 0x200 | 0x400;
            if env
                .call_method(
                    &decor_view,
                    jni_str!("setSystemUiVisibility"),
                    jni_sig!("(I)V"),
                    &[JValue::Int(flags)],
                )
                .is_err()
            {
                clear_exception(env);
            }
        }
        // IMPORTANT: Do NOT use FLAG_LAYOUT_NO_LIMITS - it prevents proper IME resize
    });
}

// ---------------------------------------------------------------------------
// Classificação de arquivos
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Image,
    Document,
    Audio,
    Video,
    Archive,
    Apk,
    Other,
}

impl FileKind {
    pub fn label(self) -> &'static str {
        match self {
            FileKind::Image => "Imagem",
            FileKind::Document => "Documento",
            FileKind::Audio => "Áudio",
            FileKind::Video => "Vídeo",
            FileKind::Archive => "Compactado",
            FileKind::Apk => "APK",
            FileKind::Other => "Outro",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            FileKind::Image => "IMG",
            FileKind::Document => "DOC",
            FileKind::Audio => "AUD",
            FileKind::Video => "VID",
            FileKind::Archive => "ZIP",
            FileKind::Apk => "APK",
            FileKind::Other => "ARQ",
        }
    }
}

pub const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "heic", "heif", "avif", "svg", "tif", "tiff",
    "ico",
];

const DOCUMENT_EXTS: &[&str] = &[
    "txt", "md", "pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx",
    "odp", "json", "xml", "yaml", "yml", "html", "htm", "log", "ini", "toml", "js", "ts", "tsx",
    "jsx", "py", "rs", "c", "h", "cpp", "hpp", "java", "kt", "go", "sh", "bat", "sql", "css",
    "epub",
];
const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "amr", "mid", "midi",
];
const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "3gp", "m4v", "flv", "wmv", "ts",
];
const ARCHIVE_EXTS: &[&str] = &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "jar"];


/// Reaplica o modo imersivo (útil no onResume do Android).
/// Deve ser chamado sempre que o app voltar ao foreground.

pub fn ext_lower(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() && ext.len() <= 8 => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

pub fn is_image_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    IMAGE_EXTS.contains(&ext_lower(name).as_str())
}

pub fn classify(name: &str, is_dir: bool) -> FileKind {
    if is_dir {
        return FileKind::Other;
    }
    let ext = ext_lower(name);
    if IMAGE_EXTS.contains(&ext.as_str()) {
        FileKind::Image
    } else if DOCUMENT_EXTS.contains(&ext.as_str()) {
        FileKind::Document
    } else if AUDIO_EXTS.contains(&ext.as_str()) {
        FileKind::Audio
    } else if VIDEO_EXTS.contains(&ext.as_str()) {
        FileKind::Video
    } else if ARCHIVE_EXTS.contains(&ext.as_str()) {
        FileKind::Archive
    } else if ext == "apk" || ext == "apks" || ext == "xapk" {
        FileKind::Apk
    } else {
        FileKind::Other
    }
}

pub fn display_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

// ---------------------------------------------------------------------------
// Scanner do armazenamento
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DeviceEntry {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub mtime: u64,
    pub is_image: bool,
    pub kind: FileKind,
}

impl DeviceEntry {
    pub fn kind_label(&self) -> &'static str {
        self.kind.label()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScanOutcome {
    pub entries: Vec<DeviceEntry>,
    pub errors: SmallVec<[String; 4]>,
    pub truncated: bool,
}

fn scan_blocking() -> ScanOutcome {
    let mut outcome = ScanOutcome::default();
    if !is_android() {
        outcome
            .errors
            .push("Galeria do aparelho disponível apenas no Android.".into());
        return outcome;
    }
    let root = PathBuf::from(DEVICE_ROOT);
    if let Err(e) = std::fs::read_dir(&root) {
        outcome
            .errors
            .push(format!("Sem acesso a {}: {e}", root.display()));
        return outcome;
    }
    
    // Collect all directories to scan first (breadth-first to respect depth)
    let mut dirs_to_scan: Vec<(PathBuf, usize)> = vec![(root, 0)];
    let mut all_dirs: Vec<(PathBuf, usize)> = Vec::new();
    
    while let Some((dir, depth)) = dirs_to_scan.pop() {
        if depth > MAX_SCAN_DEPTH {
            continue;
        }
        all_dirs.push((dir.clone(), depth));
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if let Ok(ft) = ent.file_type() {
                    if ft.is_dir() && !ft.is_symlink() {
                        let lower = name.to_ascii_lowercase();
                        if depth == 0 && lower == "android" {
                            let media = ent.path().join("media");
                            if media.is_dir() {
                                dirs_to_scan.push((media, depth + 1));
                            }
                            continue;
                        }
                        if lower == "lost.dir" {
                            continue;
                        }
                        dirs_to_scan.push((ent.path(), depth + 1));
                    }
                }
            }
        }
    }
    
    // Parallel scan of all directories
    let all_entries: Vec<DeviceEntry> = all_dirs
        .into_par_iter()
        .flat_map(|(dir, _depth)| {
            let mut local_entries = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    if local_entries.len() >= MAX_SCAN_ENTRIES {
                        break;
                    }
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let ft = match ent.file_type() {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                    if ft.is_symlink() || ft.is_dir() {
                        continue;
                    }
                    let path = ent.path();
                    let md = match ent.metadata() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let size = md.len();
                    if size == 0 {
                        continue;
                    }
                    let mtime = md
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let kind = classify(&name, false);
                    local_entries.push(DeviceEntry {
                        path: path.to_string_lossy().to_string(),
                        name,
                        size,
                        mtime,
                        is_image: kind == FileKind::Image,
                        kind,
                    });
                }
            }
            local_entries
        })
        .collect();
    
    // Sort by mtime desc
    let mut out = all_entries;
    out.sort_by(|a, b| {
        b.mtime
            .cmp(&a.mtime)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    
    if out.len() > MAX_SCAN_ENTRIES {
        out.truncate(MAX_SCAN_ENTRIES);
        outcome.truncated = true;
    }
    outcome.entries = out;
    outcome
}

/// Inicia o escaneamento em segundo plano; o resultado chega pelo `Receiver`.
pub fn spawn_scan() -> std::sync::mpsc::Receiver<ScanOutcome> {
    let (tx, rx) = std::sync::mpsc::channel();
    let tx_fail = tx.clone();
    let spawned = std::thread::Builder::new()
        .name("xc-scan".into())
        .spawn(move || {
            let outcome = scan_blocking();
            let _ = tx.send(outcome);
        });
    if let Err(e) = spawned {
        let mut errs = SmallVec::<[String; 4]>::new();
        errs.push(format!("Não foi possível iniciar a busca de arquivos: {e}"));
        let _ = tx_fail.send(ScanOutcome {
            entries: Vec::new(),
            errors: errs,
            truncated: false,
        });
    }
    rx
}

// ---------------------------------------------------------------------------
// Leitura de texto de anexos
// ---------------------------------------------------------------------------

/// Lê até `max_bytes` de um arquivo de texto. Recusa binários (NUL/controle).
pub fn read_text_attachment(path: &str, max_bytes: usize) -> Result<String, String> {
    let md = std::fs::metadata(path).map_err(|e| format!("sem acesso: {e}"))?;
    if !md.is_file() {
        return Err("não é um arquivo".into());
    }
    if md.len() == 0 {
        return Err("arquivo vazio".into());
    }
    if md.len() > 256 * 1024 * 1024 {
        return Err("arquivo grande demais".into());
    }
    let mut f = std::fs::File::open(path).map_err(|e| format!("falha ao abrir: {e}"))?;
    let mut buf = Vec::new();
    f.by_ref()
        .take(max_bytes as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("falha ao ler: {e}"))?;
    if buf.is_empty() {
        return Err("arquivo vazio".into());
    }
    let sample = &buf[..buf.len().min(4096)];
    if sample.contains(&0) {
        return Err("arquivo binário".into());
    }
    let ctrl = sample
        .iter()
        .filter(|&&b| b < 9 || (b > 13 && b < 32 && b != 27))
        .count();
    if ctrl * 10 > sample.len() {
        return Err("arquivo binário".into());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

// ---------------------------------------------------------------------------
// Miniaturas (worker em segundo plano + cache limitado de texturas)
// ---------------------------------------------------------------------------

fn decode_thumb(path: &str) -> Result<ColorImage, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let thumb = img.thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgba8();
    let (w, h) = thumb.dimensions();
    Ok(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        thumb.as_raw(),
    ))
}

pub struct ThumbnailCache {
    textures: AHashMap<String, TextureHandle>,
    order: VecDeque<String>,
    failed: AHashSet<String>,
    pending: Arc<Mutex<AHashSet<String>>>,
    tx: Option<std::sync::mpsc::SyncSender<String>>,
    rx: std::sync::mpsc::Receiver<(String, Result<ColorImage, String>)>,
    last_poll: Instant,
}

impl ThumbnailCache {
    pub fn new() -> Self {
        let pending: Arc<Mutex<AHashSet<String>>> = Arc::new(Mutex::new(AHashSet::default()));
        let (tx, req_rx) = std::sync::mpsc::sync_channel::<String>(32);
        let (res_tx, rx) = std::sync::mpsc::channel::<(String, Result<ColorImage, String>)>();
        let pending_worker = pending.clone();
        let spawned = std::thread::Builder::new()
            .name("xc-thumb".into())
            .spawn(move || {
                for path in req_rx {
                    let res = decode_thumb(&path);
                    let _ = res_tx.send((path.clone(), res));
                    if let Ok(mut set) = pending_worker.lock() {
                        set.remove(&path);
                    }
                }
            });
        let tx = if spawned.is_err() { None } else { Some(tx) };
        Self {
            textures: AHashMap::default(),
            order: VecDeque::new(),
            failed: AHashSet::default(),
            pending,
            tx,
            rx,
            last_poll: Instant::now(),
        }
    }

    /// Drena resultados prontos e atualiza o cache de texturas. Deve ser
    /// chamado uma vez por frame.
    pub fn poll(&mut self, ctx: &Context) {
        let mut got = 0usize;
        while let Ok((path, res)) = self.rx.try_recv() {
            got += 1;
            match res {
                Ok(img) => {
                    let tex = ctx.load_texture(
                        format!("xc-thumb:{path}"),
                        img,
                        TextureOptions::LINEAR,
                    );
                    if self.textures.insert(path.clone(), tex).is_some() {
                        if let Some(pos) = self.order.iter().position(|p| p == &path) {
                            self.order.remove(pos);
                        }
                    }
                    self.order.push_back(path);
                }
                Err(_) => {
                    self.failed.insert(path);
                }
            }
            if got >= 24 {
                break;
            }
        }
        while self.order.len() > THUMB_MAX {
            if let Some(old) = self.order.pop_front() {
                self.textures.remove(&old);
            }
        }
        if self.failed.len() > 4000 {
            self.failed.clear();
        }
        let has_pending = self
            .pending
            .lock()
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if got > 0 || has_pending {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    /// Retorna a textura pronta (clonada) ou enfileira o decode e retorna None.
    pub fn request(&mut self, ctx: &Context, path: &str) -> Option<TextureHandle> {
        if let Some(t) = self.textures.get(path) {
            return Some(t.clone());
        }
        if self.failed.contains(path) {
            return None;
        }
        let mut queued = false;
        if let Some(tx) = &self.tx {
            let already = self
                .pending
                .lock()
                .map(|s| s.contains(path))
                .unwrap_or(false);
            if !already {
                if let Ok(mut set) = self.pending.lock() {
                    set.insert(path.to_string());
                }
                match tx.try_send(path.to_string()) {
                    Ok(()) => queued = true,
                    Err(std::sync::mpsc::TrySendError::Full(_)) => {
                        if let Ok(mut set) = self.pending.lock() {
                            set.remove(path);
                        }
                    }
                    Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                        if let Ok(mut set) = self.pending.lock() {
                            set.remove(path);
                        }
                        self.failed.insert(path.to_string());
                    }
                }
            } else {
                queued = true;
            }
        } else {
            self.failed.insert(path.to_string());
        }
        if queued {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        None
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.order.clear();
        self.failed.clear();
    }
}

impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Contador de gerações para descartar resultados de scans antigos.
pub fn next_generation() -> u64 {
    static GEN: AtomicU64 = AtomicU64::new(1);
    GEN.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_by_extension() {
        assert_eq!(classify("foto.JPG", false), FileKind::Image);
        assert_eq!(classify("nota.md", false), FileKind::Document);
        assert_eq!(classify("musica.mp3", false), FileKind::Audio);
        assert_eq!(classify("video.mp4", false), FileKind::Video);
        assert_eq!(classify("backup.zip", false), FileKind::Archive);
        assert_eq!(classify("app.apk", false), FileKind::Apk);
        assert_eq!(classify("sem_extensao", false), FileKind::Other);
        assert!(is_image_path("/storage/emulated/0/DCIM/a.webp"));
        assert!(!is_image_path("/storage/emulated/0/Download/a.pdf"));
    }

    #[test]
    fn classifies_and_formats_size() {
        assert_eq!(display_size(512), "512 B");
        assert_eq!(display_size(2048), "2.0 KB");
        assert_eq!(display_size(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn text_attachment_reads_and_rejects_binary() {
        let dir = std::env::temp_dir().join(format!(
            "xc-storage-test-{}-{}",
            std::process::id(),
            next_generation()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let txt = dir.join("nota.txt");
        std::fs::write(&txt, "linha 1\nlinha 2\n").unwrap();
        let s = read_text_attachment(txt.to_str().unwrap(), 1024).unwrap();
        assert!(s.contains("linha 1"));
        // Cap respeitado.
        let s2 = read_text_attachment(txt.to_str().unwrap(), 5).unwrap();
        assert_eq!(s2.len(), 5);
        let bin = dir.join("bin.dat");
        std::fs::write(&bin, [0u8, 1, 2, 3, 4, 5]).unwrap();
        assert!(read_text_attachment(bin.to_str().unwrap(), 1024).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
